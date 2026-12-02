use crate::{
    files::ordinary_path,
    model::Project,
    storage::{self, CLAUDE_SKILL, INSTRUCTIONS, atomic},
};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const SHARED: &str = ".agents/skills/be4fter/SKILL.md";
const SKILL: &str = include_str!("../skills/be4fter/SKILL.md");
const OLD_SKILL: &str = "fdf202e224e09959dc6de010681913f720485c07bd03b602e4040e72d0732b38";
pub fn doctor(p: &Project) -> Result<bool> {
    let mut ok = true;
    for (label, result) in [
        ("project plan", p.validate()),
        (
            "shared skill",
            read_file(SHARED).and_then(|data| {
                ensure!(data.is_some(), "missing skill");
                Ok(())
            }),
        ),
        (
            "agent instructions",
            read_file("AGENTS.md").and_then(|s| {
                ensure!(
                    s.is_some_and(|s| s.contains("<!-- be4fter:start -->")),
                    "missing Be4fter section"
                );
                Ok(())
            }),
        ),
        (
            "local check approval",
            storage::checks_trusted(&p.plan).and_then(|trusted| {
                ensure!(trusted, "review and approve checks in this checkout");
                Ok(())
            }),
        ),
    ] {
        match result {
            Ok(()) => println!("ok: {label}"),
            Err(e) => {
                ok = false;
                println!("attention: {label}: {e}");
            }
        }
    }
    Ok(ok)
}
fn read_file(name: &str) -> Result<Option<String>> {
    let path = Path::new(name);
    ordinary_path(path)?;
    if path.try_exists()? {
        Ok(Some(fs::read_to_string(path)?))
    } else {
        Ok(None)
    }
}
fn known_skill(text: &str) -> bool {
    let normalized = text.replace("\r\n", "\n");
    normalized == SKILL.replace("\r\n", "\n")
        || matches!(
            format!("{:x}", Sha256::digest(normalized.as_bytes())).as_str(),
            OLD_SKILL | "23cdde9c1d7f16c23fbdf3d4e1b28ad50fdbef49d17fa1d3fde9c5dcbbc1150c"
        )
}
pub fn upgrade() -> Result<()> {
    match read_file(SHARED)? {
        Some(v) if !known_skill(&v) => println!("Preserved customized {SHARED}."),
        _ => {
            atomic(Path::new(SHARED), SKILL.as_bytes())?;
            println!("Installed Be4fter {} skill.", env!("CARGO_PKG_VERSION"));
        }
    }
    Ok(())
}
pub fn uninstall(apply: bool, project_lock: fs::File) -> Result<()> {
    let mut edits = Vec::new();
    if let Some(original) = read_file("AGENTS.md")? {
        // Remove only a complete stock block; preserve owner text and its original newlines.
        let lf = INSTRUCTIONS.trim_end_matches('\n');
        let crlf = lf.replace('\n', "\r\n");
        if let Some((start, block)) = [lf, crlf.as_str()]
            .into_iter()
            .find_map(|b| original.find(b).map(|i| (i, b)))
        {
            let mut rest = original;
            let end = start + block.len();
            let newline = if rest[end..].starts_with("\r\n") {
                2
            } else {
                usize::from(rest[end..].starts_with('\n'))
            };
            let inserted = start >= 2 && rest[..start].ends_with("\n\n");
            rest.replace_range(start - if inserted { 2 } else { 0 }..end + newline, "");
            edits.push(("AGENTS.md", rest));
        }
    }
    if read_file(SHARED)?.is_some_and(|s| known_skill(&s)) {
        edits.push((SHARED, String::new()));
    }
    let claude = ".claude/skills/be4fter/SKILL.md";
    if read_file(claude)?.is_some_and(|s| s.replace("\r\n", "\n").as_bytes() == CLAUDE_SKILL) {
        edits.push((claude, String::new()));
    }
    for file in ["CLAUDE.md", "GEMINI.md"] {
        let receipt = format!("local/owned-{file}.json");
        if let Ok(original) = storage::read::<String>(&receipt)
            && let Some(current) = read_file(file)?
        {
            let appended = if original.is_empty() {
                "@AGENTS.md\n".into()
            } else {
                format!("{original}\n\n@AGENTS.md\n")
            };
            if current == appended {
                edits.push((file, original));
            }
        }
    }
    for (file, _) in &edits {
        println!("Remove Be4fter integration from {file}");
    }
    let parent = Path::new(".be4fter-retired");
    let backup = parent.join(format!("project-{}", storage::now()));
    println!("Move project state to {}", backup.display());
    if !apply {
        println!("Preview only. Repeat uninstall --apply to detach this project.");
        return Ok(());
    }
    ordinary_path(&backup)?;
    ensure!(
        !backup.try_exists()?,
        "backup already exists; try again in a moment"
    );
    let ignore = parent.join(".gitignore");
    ordinary_path(&ignore)?;
    if ignore.try_exists()? {
        ensure!(
            fs::read_to_string(&ignore)?.lines().any(|s| s == "*"),
            "backup directory must be ignored"
        );
    } else {
        atomic(&ignore, b"*\n")?;
    }
    for (name, remaining) in edits {
        if remaining.is_empty() {
            fs::remove_file(name)?;
        } else {
            atomic(Path::new(name), remaining.as_bytes())?;
        }
    }
    let trust = storage::trust_path()?;
    ordinary_path(&trust)?;
    if trust.try_exists()? {
        fs::remove_file(trust)?;
    }
    drop(project_lock);
    fs::rename(storage::DIR, &backup).context("moving project state to backup")?;
    Ok(())
}
