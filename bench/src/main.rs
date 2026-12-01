use std::{env, error::Error, fs, path::Path, process::Command};

fn main() -> Result<(), Box<dyn Error>> {
    let bin = Path::new(
        &env::args()
            .nth(1)
            .ok_or("supply the Be4fter executable path")?,
    )
    .canonicalize()?;
    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    let run = |args: &[&str]| -> Result<String, Box<dyn Error>> {
        let out = Command::new(&bin).args(args).current_dir(root).output()?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
        }
        Ok(String::from_utf8(out.stdout)?)
    };
    run(&["init"])?;
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/greeting");
    for name in ["blueprint.json", "tasks.json"] {
        fs::copy(example.join(name), root.join(".be4fter").join(name))?;
    }
    run(&["approve", "Greeting fixture"])?;
    let tokenizer = tiktoken_rs::o200k_base_singleton();
    for (item, content) in [
        (
            "AGENTS.md section",
            fs::read_to_string(root.join("AGENTS.md"))?,
        ),
        (
            "Agent skill",
            fs::read_to_string(root.join(".agents/skills/be4fter/SKILL.md"))?,
        ),
        ("status", run(&["status"])?),
        ("context", run(&["context"])?),
    ] {
        println!(
            "{item}: {} tokens, {} bytes",
            tokenizer.encode_ordinary(&content).len(),
            content.len()
        );
    }
    Ok(())
}
