mod checkpoint;
mod files;
mod maintenance;
mod milestones;
mod model;
mod runner;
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
  task block|skip|cancel TASK REASON | task reopen TASK
  task depend|undepend TASK PREREQUISITE
  remember TASK TEXT | context [TASK] [--full]
  restore ID --file PATH [--preview|--apply]
  check --requirement ID | check --stale
  milestone archive | milestone start NAME\n  audit | status --json | report --compact | history --limit N | diff [ID] --stat\n  doctor | upgrade | uninstall [--preview|--apply]\n  plan                          Show draft, linked tasks and check commands
  approve REASON                Record a reviewed blueprint revision
  decide TEXT                   Record a project decision
  status | next | context       Show progress or the next task
  before [TASK] | after [TASK]  Omit TASK in a single-task quick project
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

fn context(p: &Project, id: Option<&str>, full: bool) -> Result<()> {
    let limit = if full { usize::MAX } else { 3 };
    let abbreviated = std::cell::Cell::new(false);
    let excerpt = |s: &str, max| {
        if full {
            return s.to_owned();
        }
        if s.chars().nth(max).is_some() {
            abbreviated.set(true);
        }
        bounded(s, max)
    };
    let selected = match id {
        Some(id) => Some(&p.tasks[p.task(id)?]),
        None => p.next(),
    };
    let rows = verify::rows(p, false)?;
    let passed = rows.iter().filter(|r| r.state == "pass").count();
    println!("Verified: {passed}/{}", rows.len());
    let (_, _, percent) = p.progress();
    println!(
        "BE4FTER | {percent}% complete | {} | {}\nGoal: {}",
        p.mode(),
        if p.approved() { "approved" } else { "draft" },
        excerpt(&p.plan.goal, 180)
    );
    if let Some(t) = selected {
        println!("Current task: {} — {}", t.id, excerpt(&t.title, 120));
        println!("State: {}", t.status.label());
        if !t.depends_on.is_empty() {
            println!("Depends on: {}", excerpt(&t.depends_on.join(", "), 140));
        }
        for r in p
            .plan
            .requirements
            .iter()
            .filter(|r| t.requirements.contains(&r.id))
            .take(limit)
        {
            println!("{}: {}", r.id, excerpt(&r.criterion, 140));
        }
        if t.requirements.len() > limit {
            println!("See plan for remaining criteria.");
        }
        if let Some(next) = p.tasks.iter().find(|n| n.id != t.id && p.actionable(n)) {
            println!("Next task: {} — {}", next.id, excerpt(&next.title, 80));
        }
    } else {
        println!("No actionable task.");
    }
    let mut blocked = 0;
    for task in &p.tasks {
        if task.status == Phase::Blocked || (task.status == Phase::Pending && !p.actionable(task)) {
            blocked += 1;
            if blocked > limit && Some(task.id.as_str()) != id {
                continue;
            }
            println!(
                "Blocked: {} — {}",
                task.id,
                excerpt(
                    &task
                        .reason
                        .clone()
                        .unwrap_or_else(|| task.depends_on.join(", ")),
                    140
                )
            );
        }
    }
    let file = std::path::Path::new(".be4fter/local/decisions.jsonl");
    files::ordinary_path(file)?;
    let mut notes = vec![];
    for line in std::fs::read_to_string(file)?.lines().rev() {
        let entry: serde_json::Value = serde_json::from_str(line)?;
        let task = entry["task"].as_str();
        if task.is_none() || task == selected.map(|t| t.id.as_str()) {
            notes.push(format!(
                "{}: {}",
                if task.is_some() { "Memory" } else { "Decision" },
                excerpt(entry["decision"].as_str().unwrap_or(""), 200)
            ));
            if notes.len() == limit {
                break;
            }
        }
    }
    for note in notes.iter().rev() {
        println!("{note}");
    }
    for row in rows
        .iter()
        .filter(|r| {
            r.state != "pass" && (selected.is_none() || r.state == "stale" || r.state == "fail")
        })
        .take(limit)
    {
        let r = row.requirement;
        let action = if r.checks.is_empty() {
            format!("review {} pass|fail FILE", r.id)
        } else {
            format!("check --requirement {}", r.id)
        };
        println!("{} {}: be4fter {}", row.state, r.id, action);
    }
    for constraint in p.plan.constraints.iter().take(limit) {
        println!("Constraint: {}", excerpt(constraint, 160));
    }
    if !full && (blocked > limit || p.plan.constraints.len() > limit || abbreviated.get()) {
        println!(
            "Full blockers and constraints: be4fter context --full ({} blocked, {} constraints)",
            blocked,
            p.plan.constraints.len()
        );
    }
    Ok(())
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
    let read_only = matches!(
        args[0],
        "context" | "status" | "plan" | "report" | "audit" | "doctor" | "history" | "next"
    );
    let (_checkout_lock, project_lock) = storage::lock(init, read_only)?;
    if let ["milestone", "start", name] = args.as_slice() {
        milestones::start(name)?;
        return Ok(true);
    }
    ensure!(
        !milestones::pending()?,
        "interrupted milestone transition; repeat milestone start with the same name"
    );
    if init {
        initialize(&args[1..])?;
        return Ok(true);
    }
    if matches!(
        args.as_slice(),
        ["uninstall"] | ["uninstall", "--preview"] | ["uninstall", "--apply"]
    ) {
        maintenance::uninstall(args.get(1) == Some(&"--apply"), project_lock)?;
        return Ok(true);
    }
    let mut p = Project::load()?;
    let implicit = matches!(args.as_slice(), ["before" | "after"]);
    let quick_id;
    let mut args = args;
    if implicit {
        ensure!(
            p.mode() == "quick" && p.tasks.len() == 1,
            "specify a task ID outside a single-task quick project"
        );
        quick_id = p.tasks[0].id.clone();
        args.push(&quick_id);
    }
    match args.as_slice() {
        ["requirement", "add", text] => p.add_requirement(text)?,
        ["task", "add", text] => p.add_task(text, None)?,
        ["task", "add", text, "--requirement", id] => p.add_task(text, Some(id))?,
        ["task", "depend" | "undepend", id, dependency] => {
            let i = p.task(id)?;
            p.task(dependency)?;
            let deps = &mut p.tasks[i].depends_on;
            if args[1] == "undepend" {
                deps.retain(|d| d != dependency);
            } else if !deps.iter().any(|d| d == dependency) {
                deps.push((*dependency).into());
            }
            p.validate_dependencies()?;
            storage::write("tasks.json", &p.tasks)?;
        }
        ["task", "reopen", id] | ["task", "block" | "skip" | "cancel", id, _] => {
            p.require_approved()?;
            let i = p.task(id)?;
            let t = &mut p.tasks[i];
            if args[1] == "reopen" {
                ensure!(
                    !matches!(t.status, Phase::Pending | Phase::InProgress),
                    "task is already open"
                );
                t.status = Phase::Pending;
                t.reason = None;
            } else {
                ensure!(!args[3].trim().is_empty(), "supply a reason");
                ensure!(
                    !matches!(t.status, Phase::Done | Phase::Skipped | Phase::Cancelled),
                    "reopen {id} first"
                );
                t.status = match args[1] {
                    "block" => Phase::Blocked,
                    "skip" => Phase::Skipped,
                    _ => Phase::Cancelled,
                };
                t.reason = Some(args[3].into());
            }
            storage::write("tasks.json", &p.tasks)?;
        }
        ["remember", id, text] => {
            p.task(id)?;
            storage::decision(text, Some(id))?;
        }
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
            storage::decision(text, None)?;
            println!("Decision recorded.");
        }
        ["doctor"] => return maintenance::doctor(&p),
        ["upgrade"] => maintenance::upgrade()?,
        ["milestone", "archive"] => milestones::archive(&p)?,
        ["status", "--json"] => verify::json_status(&p)?,
        ["report", "--compact"] => {
            verify::report(&p, false)?;
        }
        ["audit"] => verify::audit(&p)?,
        ["status"] => {
            verify::report(&p, false)?;
        }
        ["report"] => {
            verify::report(&p, true)?;
        }
        ["context"] => context(&p, None, false)?,
        ["context", "--full"] => context(&p, None, true)?,
        ["context", id, "--full"] => context(&p, Some(id), true)?,
        ["context", id] => context(&p, Some(id), false)?,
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
            ensure!(
                p.actionable(&p.tasks[i]),
                "{id} is not actionable; inspect its state and prerequisites"
            );
            if p.tasks[i].status == Phase::Pending {
                task_checkpoint(&p, &format!("Before {id}"))?;
                p.tasks[i].status = Phase::InProgress;
                storage::write("tasks.json", &p.tasks)?;
            }
            if implicit {
                context(&p, Some(id), false)?;
            } else {
                println!("{id} in progress.");
            }
        }
        ["after", id] => {
            p.require_approved()?;
            let i = p.task(id)?;
            ensure!(
                matches!(p.tasks[i].status, Phase::InProgress | Phase::Done),
                "start {id} with before first"
            );
            if p.tasks[i].status == Phase::InProgress {
                ensure!(
                    p.actionable(&p.tasks[i]),
                    "complete the prerequisites first"
                );
                let checks: Vec<_> = p.tasks[i]
                    .requirements
                    .iter()
                    .filter(|req| {
                        !p.tasks.iter().any(|other| {
                            other.id != *id
                                && other.requirements.contains(req)
                                && matches!(
                                    other.status,
                                    Phase::Pending | Phase::InProgress | Phase::Blocked
                                )
                        })
                    })
                    .cloned()
                    .collect();
                if !verify::run(&p, Some(&checks), implicit)? {
                    eprintln!(
                        "{id} remains in progress. See be4fter report for the check results."
                    );
                    return Ok(false);
                }
                task_checkpoint(&p, &format!("After {id}"))?;
                p.tasks[i].status = Phase::Done;
                storage::write("tasks.json", &p.tasks)?;
            }
            if implicit {
                verify::report(&p, false)?;
            } else {
                println!("{id} done. See status for requirement verification.");
            }
        }
        ["history"] => checkpoint::history(usize::MAX)?,
        ["checkpoint", label] => checkpoint::checkpoint(label, p.config.keep_checkpoints)?,
        ["history", "--limit", n] => checkpoint::history(n.parse()?)?,
        ["diff", "--stat"] => checkpoint::diff(None, true)?,
        ["diff", id, "--stat"] => checkpoint::diff(Some(id), true)?,
        ["diff"] => checkpoint::diff(None, false)?,
        ["diff", id] => checkpoint::diff(Some(id), false)?,
        ["restore", id, opts @ ..] => {
            let mut selected = None;
            let mut apply = None;
            let mut flags = opts.iter().copied();
            while let Some(flag) = flags.next() {
                match flag {
                    "--file" if selected.is_none() => {
                        selected =
                            Some(flags.next().ok_or_else(|| {
                                anyhow::anyhow!("--file requires a relative path")
                            })?)
                    }
                    "--apply" | "--preview" if apply.is_none() => apply = Some(flag == "--apply"),
                    _ => bail!("invalid restore option {flag}"),
                }
            }
            checkpoint::restore(
                id,
                apply.unwrap_or(false),
                p.config.keep_checkpoints,
                selected,
            )?;
        }
        ["review", id, state, file] => verify::review(&p, id, state, file)?,
        ["check", "--requirement", _] | ["check", "--stale"] => {
            p.require_approved()?;
            let rows = verify::rows(&p, false)?;
            let ids: Vec<_> = rows
                .iter()
                .filter(|r| {
                    if args[1] == "--stale" {
                        r.state == "stale"
                    } else {
                        r.requirement.id == args[2]
                    }
                })
                .map(|r| r.requirement.id.clone())
                .collect();
            ensure!(
                args[1] == "--stale" || !ids.is_empty(),
                "unknown requirement"
            );
            verify::run(&p, Some(&ids), false)?;
            let mut ok = true;
            for row in verify::rows(&p, false)?
                .into_iter()
                .filter(|r| ids.contains(&r.requirement.id))
            {
                println!("{} [{}]", row.requirement.id, row.state);
                ok &= row.state == "pass";
            }
            return Ok(ok);
        }
        ["check"] => {
            let ok = verify::run(&p, None, false)?;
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
