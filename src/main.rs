mod checkpoint;
mod files;
mod model;
mod storage;
mod verify;

use anyhow::{Result, bail, ensure};
use model::{Approval, Phase, Project};
use std::process::ExitCode;

const HELP: &str = "Be4fter — local project memory and verification

  init [--goal TEXT] [--mode auto|quick|standard|strict] [--agent NAME]...
    Agents: claude, gemini, codex, opencode, cursor, copilot
  requirement add TEXT          Add a criterion to the draft
  task add TEXT [--requirement ID]  Link a new task to a requirement
  plan                          Show draft, linked tasks and check commands
  approve REASON                Record a reviewed blueprint revision
  decide TEXT                   Record a project decision
  status | next | context       Show progress or the next task
  before TASK | after TASK      Start or finish a task, with Git checkpoints
  checkpoint LABEL | history    Save or list recovery points
  diff [ID]                     Compare a checkpoint to working files
  restore ID --preview          Preview file creations, replacements and removals
  restore ID --apply            Confirm restore and save a recovery point
  check                         Run approved checks; exit 1 until release-ready
  review REQ pass|fail FILE     Record a human review with an evidence file
  report                        Print a Markdown readiness report

Quote multiword arguments. Run in the project or any of its subdirectories.";

fn initialize(args: &[&str]) -> Result<()> {
    let mut goal = None;
    let mut mode = None;
    let mut agents = Vec::new();
    for pair in args.chunks(2) {
        match pair {
            ["--goal", v] if goal.is_none() => goal = Some(*v),
            ["--mode", v] if mode.is_none() => mode = Some(*v),
            [
                "--agent",
                name @ ("claude" | "gemini" | "codex" | "opencode" | "cursor" | "copilot"),
            ] => {
                agents.push(*name);
            }
            ["--agent", ..] => {
                bail!("--agent needs one of: claude, gemini, codex, opencode, cursor, copilot")
            }
            _ => bail!(
                "use init [--goal TEXT] [--mode auto|quick|standard|strict] [--agent NAME]..."
            ),
        }
    }
    storage::init(goal, mode, &agents)?;
    checkpoint::baseline(Project::load()?.config.keep_checkpoints)
}

fn task_checkpoint(p: &Project, label: &str) -> Result<()> {
    if files::git_root()?.is_some() {
        checkpoint::checkpoint(label, p.config.keep_checkpoints)
    } else {
        ensure!(
            p.mode() != "strict",
            "strict tasks require a Git worktree for checkpoints"
        );
        println!("Working without Git; recovery checkpoint unavailable.");
        Ok(())
    }
}

fn bounded(s: &str, limit: usize) -> String {
    let mut chars = s.chars();
    let mut text: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        text.push('…');
    }
    text
}

fn context(p: &Project) {
    let (_, _, percent) = p.progress();
    println!(
        "BE4FTER | {percent}% complete | {} | {}\nGoal: {}",
        p.mode(),
        if p.approved() { "approved" } else { "draft" },
        bounded(&p.plan.goal, 180)
    );
    if let Some(t) = p.next() {
        println!("Current task: {} — {}", t.id, bounded(&t.title, 120));
        for r in p
            .plan
            .requirements
            .iter()
            .filter(|r| t.requirements.contains(&r.id))
            .take(3)
        {
            println!("{}: {}", r.id, bounded(&r.criterion, 140));
        }
        if t.requirements.len() > 3 {
            println!("See plan for remaining criteria.");
        }
        if let Some(next) = p
            .tasks
            .iter()
            .find(|n| n.id != t.id && n.status != Phase::Done)
        {
            println!("Next task: {} — {}", next.id, bounded(&next.title, 80));
        }
    } else {
        println!("No open task. Review release readiness with check.");
    }
    if !p.plan.constraints.is_empty() {
        println!(
            "Constraints: {}",
            bounded(&p.plan.constraints.join(" | "), 180)
        );
    }
}

fn run() -> Result<bool> {
    let argv: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = argv.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            return Ok(true);
        }
        ["--version" | "-V"] => {
            println!("be4fter {}", env!("CARGO_PKG_VERSION"));
            return Ok(true);
        }
        _ => (),
    }
    let init = args[0] == "init";
    storage::locate(init)?;
    let _lock = storage::lock(init)?;
    if init {
        initialize(&args[1..])?;
        return Ok(true);
    }
    let mut p = Project::load()?;
    match args.as_slice() {
        ["requirement", "add", text] => p.add_requirement(text)?,
        ["task", "add", text] => p.add_task(text, None)?,
        ["task", "add", text, "--requirement", id] => p.add_task(text, Some(id))?,
        ["plan"] => {
            println!(
                "{} blueprint ({} mode)\n{}\nTasks:\n{}",
                if p.approved() { "Approved" } else { "Draft" },
                p.mode(),
                serde_json::to_string_pretty(&p.plan)?,
                serde_json::to_string_pretty(&p.tasks)?
            );
            if !p.approved()
                && let Some(last) = p.approvals.last()
            {
                println!(
                    "Previous approved blueprint:\n{}",
                    serde_json::to_string_pretty(&last.blueprint)?
                );
            }
        }
        ["approve", reason] => {
            ensure!(!reason.trim().is_empty(), "supply the scope decision");
            p.validate()?;
            if p.approved() {
                println!(
                    "Confirmed existing blueprint revision {}.",
                    p.approvals.len()
                );
            } else {
                p.approvals.push(Approval {
                    time: storage::now(),
                    reason: (*reason).into(),
                    blueprint: p.plan.clone(),
                });
                storage::write("approvals.json", &p.approvals)?;
                println!("Approved blueprint revision {}.", p.approvals.len());
            }
            storage::trust_checks(&p.plan)?;
        }
        ["decide", text] => {
            storage::decision(text)?;
            println!("Decision recorded.");
        }
        ["status"] => {
            verify::report(&p, false)?;
        }
        ["report"] => {
            verify::report(&p, true)?;
        }
        ["context"] => context(&p),
        ["next"] => match p.next() {
            Some(t) => println!(
                "{} [{}] {} ({})",
                t.id,
                t.status.label(),
                t.title,
                t.requirements.join(", ")
            ),
            None => println!("No open tasks."),
        },
        ["before", id] => {
            p.require_approved()?;
            let i = p.task(id)?;
            ensure!(p.tasks[i].status != Phase::Done, "{id} already completed");
            if p.tasks[i].status == Phase::Pending {
                task_checkpoint(&p, &format!("Before {id}"))?;
                p.tasks[i].status = Phase::InProgress;
                storage::write("tasks.json", &p.tasks)?;
            }
            println!("{id} in progress.");
        }
        ["after", id] => {
            p.require_approved()?;
            let i = p.task(id)?;
            ensure!(
                p.tasks[i].status != Phase::Pending,
                "start {id} with before first"
            );
            if p.tasks[i].status == Phase::InProgress {
                if !verify::run(&p, Some(&p.tasks[i].requirements))? {
                    eprintln!(
                        "{id} remains in progress. See be4fter report for the check results."
                    );
                    return Ok(false);
                }
                task_checkpoint(&p, &format!("After {id}"))?;
                p.tasks[i].status = Phase::Done;
                storage::write("tasks.json", &p.tasks)?;
            }
            println!("{id} done. See status for requirement verification.");
        }
        ["history"] => checkpoint::history()?,
        ["checkpoint", label] => checkpoint::checkpoint(label, p.config.keep_checkpoints)?,
        ["diff"] => checkpoint::diff(None)?,
        ["diff", id] => checkpoint::diff(Some(id))?,
        ["restore", id] | ["restore", id, "--preview"] => {
            checkpoint::restore(id, false, p.config.keep_checkpoints)?
        }
        ["restore", id, "--apply"] => checkpoint::restore(id, true, p.config.keep_checkpoints)?,
        ["review", id, state, file] => verify::review(&p, id, state, file)?,
        ["check"] => {
            let ok = verify::run(&p, None)?;
            return Ok(verify::report(&p, true)? && ok);
        }
        _ => bail!("unrecognized command or arguments\n{HELP}"),
    }
    Ok(true)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(err) => {
            eprintln!("be4fter: {err:#}");
            ExitCode::from(2)
        }
    }
}
