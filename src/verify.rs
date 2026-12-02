use crate::{
    files::{file_hash, inventory, mode, ordinary_path},
    model::{Project, Requirement},
    storage::{now, read, write},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path, process::Command};

#[derive(Serialize, Deserialize)]
pub struct Evidence {
    fingerprint: String,
    time: u64,
    pass: bool,
    details: Vec<String>,
    artifact: Option<(String, String)>,
}
pub type Records = BTreeMap<String, Evidence>;
const FILE: &str = "local/verification.json";

struct Sources {
    paths: Vec<String>,
    hashes: BTreeMap<String, sha2::digest::Output<Sha256>>,
}
impl Sources {
    fn new() -> Result<Self> {
        Ok(Self {
            paths: inventory()?,
            hashes: BTreeMap::new(),
        })
    }
    fn fingerprint(&mut self, req: &Requirement, revision: usize) -> Result<String> {
        let mut hash = Sha256::new();
        hash.update(revision.to_string());
        hash.update(serde_json::to_vec(req)?);
        if req.sensitive {
            hash.update(serde_json::to_vec(&crate::storage::requirement_scripts(
                req,
            )?)?);
        }
        if req.inputs.is_empty() && self.paths.len() >= 512 && self.hashes.is_empty() {
            let workers = std::thread::available_parallelism()
                .map_or(1, usize::from)
                .min(8);
            std::thread::scope(|scope| -> Result<()> {
                let mut handles = Vec::new();
                for part in self.paths.chunks(self.paths.len().div_ceil(workers)) {
                    handles.push(scope.spawn(|| {
                        part.iter()
                            .map(|path| Ok((path.clone(), file_hash(path)?)))
                            .collect::<Result<Vec<_>>>()
                    }));
                }
                for worker in handles {
                    self.hashes.extend(
                        worker
                            .join()
                            .map_err(|_| anyhow::anyhow!("file hash worker stopped"))??,
                    );
                }
                Ok(())
            })?;
        }
        let mut matched = vec![false; req.inputs.len()];
        for p in &self.paths {
            let mut use_path = req.inputs.is_empty();
            for (i, input) in req.inputs.iter().enumerate() {
                if Path::new(p).starts_with(input) {
                    matched[i] = true;
                    use_path = true;
                }
            }
            if !use_path {
                continue;
            }
            let bytes = if let Some(d) = self.hashes.get(p) {
                d
            } else {
                self.hashes.entry(p.clone()).or_insert(file_hash(p)?)
            };
            hash.update((p.len() as u64).to_be_bytes());
            hash.update(p.as_bytes());
            hash.update(mode(&fs::metadata(p)?));
            hash.update(bytes);
        }
        if let Some(i) = matched.iter().position(|v| !v) {
            anyhow::bail!(
                "{} input {:?} matches no eligible files",
                req.id,
                req.inputs[i]
            );
        }
        Ok(format!("{:x}", hash.finalize()))
    }
}

fn execute(argv: &[String], config: &crate::model::Config, quiet_success: bool) -> (bool, String) {
    let mut program = argv[0].as_str();
    if cfg!(windows) && program == "npm" {
        program = "npm.cmd";
    }
    if !quiet_success {
        println!(
            "Running {}",
            serde_json::to_string(argv).unwrap_or_default()
        );
    }
    let description = format!("{argv:?}");
    match crate::runner::capture(Command::new(program).args(&argv[1..]), config) {
        Ok((passed, detail)) => {
            if !passed || !quiet_success {
                println!("{detail}");
            }
            (passed, format!("{description} -> {detail}"))
        }
        Err(err) => {
            let detail = format!("{description} -> {err}");
            eprintln!("{detail}");
            (false, detail)
        }
    }
}

pub fn run(project: &Project, ids: Option<&[String]>, quiet_success: bool) -> Result<bool> {
    project.require_approved()?;
    let reqs: Vec<_> = project
        .plan
        .requirements
        .iter()
        .filter(|r| !r.checks.is_empty() && ids.is_none_or(|s| s.contains(&r.id)))
        .collect();
    if reqs.is_empty() {
        return Ok(true);
    }
    let baseline = crate::storage::local_approval(&project.plan)?.context(
        "checks need local approval in this checkout; review the plan and its project scripts, then run be4fter approve REASON"
    )?;
    for req in reqs.iter().filter(|r| r.sensitive) {
        for argv in &req.checks {
            crate::storage::sensitive_check(argv, &baseline)?;
        }
    }
    crate::storage::warn_script_changes(&project.plan)?;
    let mut records: Records = read(FILE)?;
    for r in &reqs {
        records.remove(&r.id);
    }
    write(FILE, &records)?; // An interrupted run must leave selected checks unverified.
    let rev = project.approvals.len();
    let mut before = Sources::new()?;
    let mut results = Vec::new();
    for r in reqs {
        let digest = before.fingerprint(r, rev)?;
        results.push((r, digest));
    }
    let mut passed = true;
    for (req, digest) in results {
        let mut runs = Vec::new();
        for argv in &req.checks {
            if req.sensitive {
                crate::storage::sensitive_check(argv, &baseline)?;
            }
            runs.push(execute(argv, &project.config, quiet_success));
        }
        let ok = runs.iter().all(|(ok, _)| *ok);
        passed &= ok;
        records.insert(
            req.id.clone(),
            Evidence {
                fingerprint: digest,
                time: now(),
                pass: ok,
                details: runs.into_iter().map(|(_, s)| s).collect(),
                artifact: None,
            },
        );
    }
    ensure!(
        Project::load()? == *project,
        "project plan or task state changed while running checks; review the current plan and retry"
    );
    let mut after = Sources::new()?;
    for r in &project.plan.requirements {
        if r.checks.is_empty() || ids.is_some_and(|s| !s.contains(&r.id)) {
            continue;
        }
        let evidence = records.get_mut(&r.id).context("missing check result")?;
        if after.fingerprint(r, rev)? != evidence.fingerprint {
            evidence.fingerprint.clear();
            evidence
                .details
                .push("Inputs changed during this check. Rerun verification.".into());
            eprintln!(
                "{} inputs changed during verification; rerun the check.",
                r.id
            );
            passed = false;
        }
    }
    write(FILE, &records)?;
    Ok(passed)
}

pub fn review(project: &Project, id: &str, outcome: &str, path: &str) -> Result<()> {
    project.require_approved()?;
    let r = project
        .plan
        .requirements
        .iter()
        .find(|r| r.id == id)
        .context("unknown requirement")?;
    ensure!(
        r.checks.is_empty(),
        "automated requirements must run their configured checks"
    );
    ensure!(
        matches!(outcome, "pass" | "fail"),
        "review outcome must be pass or fail"
    );
    let mut sources = Sources::new()?;
    ensure!(
        sources
            .paths
            .binary_search_by(|s| s.as_str().cmp(path))
            .is_ok(),
        "review evidence must be an eligible project file"
    );
    ordinary_path(Path::new(path))?;
    ensure!(fs::metadata(path)?.len() != 0, "review evidence is empty");
    let content = format!("{:x}", file_hash(path)?);
    let mut records: Records = read(FILE)?;
    records.insert(
        id.into(),
        Evidence {
            fingerprint: sources.fingerprint(r, project.approvals.len())?,
            time: now(),
            pass: outcome == "pass",
            details: vec![format!("manual review: {path}")],
            artifact: Some((path.into(), content)),
        },
    );
    write(FILE, &records)?;
    println!("{id} manual review recorded ({outcome}).");
    Ok(())
}

pub struct Row<'a> {
    pub requirement: &'a Requirement,
    pub state: &'static str,
    pub details: String,
}

pub fn rows(project: &Project, detailed: bool) -> Result<Vec<Row<'_>>> {
    let records: Records = read(FILE)?;
    let mut sources = None;
    let approved = project.approved();
    let baseline = crate::storage::local_approval(&project.plan)?;
    let valid = project.validate();
    let mut rows = Vec::new();
    for r in &project.plan.requirements {
        let mut details = String::new();
        let state = match records.get(&r.id) {
            None => "unverified",
            Some(_) if !approved || valid.is_err() => "stale",
            Some(_) if baseline.is_none() && !r.checks.is_empty() => "unverified",
            Some(_)
                if r.sensitive
                    && r.checks.iter().any(|argv| {
                        baseline
                            .as_ref()
                            .is_none_or(|base| crate::storage::sensitive_check(argv, base).is_err())
                    }) =>
            {
                details = " (sensitive check inputs need renewed approval)".into();
                "stale"
            }
            Some(e) => {
                if sources.is_none() {
                    sources = Some(Sources::new()?);
                }
                let src = sources.as_mut().unwrap();
                let source_current = match src.fingerprint(r, project.approvals.len()) {
                    Ok(hash) => hash == e.fingerprint,
                    Err(err) => {
                        details = format!(" ({err})");
                        false
                    }
                };
                let artifact_current = if let Some((path, hash)) = &e.artifact {
                    src.paths.binary_search(path).is_ok()
                        && format!("{:x}", file_hash(path)?) == *hash
                } else {
                    true
                };
                if detailed {
                    details.push_str(&format!("\n  {} (Unix {})", e.details.join("\n  "), e.time));
                }
                if !source_current || !artifact_current {
                    "stale"
                } else if e.pass {
                    "pass"
                } else {
                    "fail"
                }
            }
        };
        rows.push(Row {
            requirement: r,
            state,
            details,
        });
    }
    Ok(rows)
}

pub fn audit(project: &Project) -> Result<()> {
    for row in rows(project, true)? {
        let r = row.requirement;
        println!(
            "{} [{}] {}\n  Criterion: {}\n  Inputs: {:?}\n  Checks: {:?}{}",
            r.id, row.state, r.title, r.criterion, r.inputs, r.checks, row.details
        );
    }
    println!(
        "Inspect implementation and test coverage for each criterion. Record subjective evidence only after human review."
    );
    Ok(())
}
pub fn json_status(project: &Project) -> Result<()> {
    let rows = rows(project, false)?;
    let (done, total, percent) = project.progress();
    let approved = project.approved();
    let valid = project.validate();
    let verified = rows.iter().filter(|r| r.state == "pass").count();
    println!(
        "{}",
        serde_json::json!({
            "schema_version":1,"goal":project.plan.goal,"mode":project.mode(),"approved":approved,
            "tasks":project.tasks,"progress":{"done":done,"total":total,"percent":percent},
            "requirements":rows.iter().map(|r|serde_json::json!({"id":r.requirement.id,"state":r.state})).collect::<Vec<_>>(),
            "verified":verified,"ready":approved&&valid.is_ok()&&total>0&&done==total&&!rows.is_empty()&&verified==rows.len(),
            "validation_error":valid.err().map(|e|e.to_string()),
        })
    );
    Ok(())
}
pub fn report(project: &Project, detailed: bool) -> Result<bool> {
    let rows = rows(project, detailed)?;
    let passed = rows.iter().filter(|r| r.state == "pass").count();
    let approved = project.approved();
    let valid = project.validate();
    let (done, total, percent) = project.progress();
    let reqs = project.plan.requirements.len();
    let ready =
        approved && valid.is_ok() && total > 0 && done == total && reqs > 0 && passed == reqs;
    println!(
        "{} — {} mode\nGoal: {}\nBlueprint: {} | Tasks: {done}/{total} ({percent}%) | Requirements verified: {passed}/{reqs}\nRelease: {}",
        if detailed {
            "# Be4fter report"
        } else {
            "Be4fter"
        },
        project.mode(),
        project.plan.goal,
        if approved { "approved" } else { "draft" },
        if ready { "ready" } else { "not ready" }
    );
    if let Err(e) = valid {
        println!("Plan needs attention: {e}");
    }
    if detailed {
        println!("\n## Tasks\n");
        for t in &project.tasks {
            println!("- [{}] {} {}", t.status.label(), t.id, t.title);
        }
        println!("\n## Requirement evidence\n");
        for row in rows {
            println!(
                "- [{}] {} {}{}",
                row.state, row.requirement.id, row.requirement.title, row.details
            );
        }
        if !project.approvals.is_empty() {
            println!("\n## Scope decisions\n");
            for a in &project.approvals {
                println!("- {}: {}", a.time, a.reason);
            }
        }
        let decisions = Path::new(".be4fter/local/decisions.jsonl");
        ordinary_path(decisions)?;
        for line in fs::read_to_string(decisions)?.lines() {
            let d: serde_json::Value = serde_json::from_str(line)?;
            println!(
                "- {}: {}",
                d["time"],
                d["decision"].as_str().context("invalid decision entry")?
            );
        }
    } else if let Some(t) = project.next() {
        println!("Next: {} {}", t.id, t.title);
    }
    Ok(ready)
}
