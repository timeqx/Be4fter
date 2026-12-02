use crate::{
    files::ordinary_path,
    model::{Blueprint, Project},
    storage::{self, read, write},
    verify,
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{fs, path::Path};

const PENDING: &str = "local/milestone-start.json";

fn exists(name: &str) -> Result<bool> {
    let path = Path::new(storage::DIR).join(name);
    ordinary_path(&path)?;
    Ok(path.try_exists()?)
}
pub fn pending() -> Result<bool> {
    exists(PENDING)
}
fn validate(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty()
            && name.len() <= 64
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            && !name.ends_with('.'),
        "use a milestone name of 1–64 letters, digits, dots, underscores or hyphens"
    );
    Ok(())
}
fn active() -> Result<String> {
    let name = if exists("milestone.json")? {
        read("milestone.json")?
    } else {
        String::from("initial")
    };
    validate(&name)?;
    Ok(name)
}
fn snapshot(p: &Project) -> Value {
    json!({"blueprint":p.plan,"tasks":p.tasks,"approvals":p.approvals,"config":p.config})
}
fn save_once(name: &str, data: &Value) -> Result<()> {
    if exists(name)? {
        let previous: Value = read(name)?;
        if previous == *data {
            return Ok(());
        }
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(serde_json::to_vec(&previous)?);
        write(&format!("{name}.revision-{digest:x}.json"), &previous)?;
    }
    write(name, data)?;
    Ok(())
}
fn evidence() -> Result<Value> {
    let path = Path::new(".be4fter/local/decisions.jsonl");
    ordinary_path(path)?;
    Ok(
        json!({"verification":read::<Value>("local/verification.json")?, "decisions":fs::read_to_string(path)?}),
    )
}
pub fn archive(p: &Project) -> Result<()> {
    ensure!(
        verify::report(p, false)?,
        "finish and verify the current milestone first"
    );
    let name = active()?;
    save_once(
        &format!("local/milestones/archive-{name}.json"),
        &evidence()?,
    )?;
    save_once(&format!("milestones/archive-{name}.json"), &snapshot(p))?;
    println!("Archived {name}.");
    Ok(())
}
pub fn start(name: &str) -> Result<()> {
    validate(name)?;
    let old = active()?;
    let resuming = pending()?;
    if resuming {
        ensure!(
            read::<String>(PENDING)? == name,
            "resume the interrupted milestone using its original name"
        );
        if old == name {
            // The active name is written last. Only journal cleanup was interrupted.
            fs::remove_file(Path::new(storage::DIR).join(PENDING))?;
            println!("Started {name}.");
            return Ok(());
        }
    }
    ensure!(
        !name.eq_ignore_ascii_case(&old) && !exists(&format!("milestones/archive-{name}.json"))?,
        "milestone name already used"
    );
    let draft = Blueprint {
        goal: name.into(),
        ..Default::default()
    };
    let archived: Value = read(&format!("milestones/archive-{old}.json"))?;
    let local: Value = read(&format!("local/milestones/archive-{old}.json"))?;
    let current = snapshot(&Project::load()?);
    let local_now = evidence()?;
    for (field, live, previous, reset) in [
        ("blueprint", &current, &archived, json!(draft)),
        ("tasks", &current, &archived, json!([])),
        ("approvals", &current, &archived, json!([])),
        ("verification", &local_now, &local, json!({})),
        ("decisions", &local_now, &local, json!("")),
    ] {
        ensure!(
            previous.get(field).is_some()
                && (live[field] == previous[field] || (resuming && live[field] == reset)),
            "{field} changed after archiving; preserve the edits before starting a new milestone"
        );
    }
    ensure!(
        current["config"] == archived["config"],
        "configuration changed after archiving"
    );
    if !resuming {
        write(PENDING, &name)?;
    }
    write("blueprint.json", &draft)?;
    for file in ["tasks.json", "approvals.json"] {
        write(file, &json!([]))?;
    }
    write("local/verification.json", &json!({}))?;
    storage::atomic(Path::new(".be4fter/local/decisions.jsonl"), b"")?;
    let trust = storage::trust_path()?;
    ordinary_path(&trust)?;
    if trust.try_exists()? {
        fs::remove_file(trust)?;
    }
    write("milestone.json", &name)?;
    fs::remove_file(Path::new(storage::DIR).join(PENDING))?;
    println!("Started {name}. Add requirements and tasks for the new draft.");
    Ok(())
}
