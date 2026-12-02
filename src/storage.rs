use crate::{
    files::{git, git_root, ordinary_path, output},
    model::*,
};
use anyhow::{Context, Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tempfile::NamedTempFile;

pub const DIR: &str = ".be4fter";
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn locate(init: bool) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let repo = git_root()?.map(|p| p.canonicalize()).transpose()?;
    for p in cwd.ancestors() {
        if p.join(DIR).exists() {
            std::env::set_current_dir(p)?;
            return Ok(());
        }
        if repo
            .as_ref()
            .is_some_and(|r| p.canonicalize().ok().as_ref() == Some(r))
        {
            break;
        }
    }
    ensure!(init, "no Be4fter project here; run be4fter init");
    if let Some(r) = repo {
        std::env::set_current_dir(r)?;
    }
    Ok(())
}

pub fn lock(init: bool, read_only: bool) -> Result<(File, File)> {
    // Keep the checkout locked while uninstall moves the directory containing the legacy lock.
    let outer_path = trust_path()?.with_extension("operation-lock");
    ordinary_path(&outer_path)?;
    fs::create_dir_all(outer_path.parent().context("missing lock directory")?)?;
    let outer = lock_file(&outer_path, read_only)?;
    let local = Path::new(".be4fter/local");
    ordinary_path(local)?;
    if init {
        fs::create_dir_all(local)?;
    }
    Ok((outer, lock_file(&local.join("project.lock"), read_only)?))
}
fn lock_file(path: &Path, read_only: bool) -> Result<File> {
    ordinary_path(path)?;
    if read_only && path.try_exists()? {
        let f = File::open(path)?;
        f.try_lock_shared()
            .context("another Be4fter operation is active; retry when it finishes")?;
        return Ok(f);
    }
    let f = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .with_context(|| format!("opening project lock {}; mutations require write access to the checkout and project state", path.display()))?;
    f.try_lock()
        .context("another Be4fter operation is active; retry when it finishes")?;
    Ok(f)
}

pub fn read<T: DeserializeOwned>(name: &str) -> Result<T> {
    let path = Path::new(DIR).join(name);
    ordinary_path(&path)?;
    serde_json::from_slice(&fs::read(&path).with_context(|| format!("reading {}", path.display()))?)
        .with_context(|| format!("invalid {}", path.display()))
}

pub(crate) fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    ordinary_path(path)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    tmp.write_all(data)?;
    if let Ok(m) = fs::metadata(path) {
        tmp.as_file().set_permissions(m.permissions())?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

pub fn write(name: &str, value: &impl Serialize) -> Result<()> {
    let mut data = serde_json::to_vec_pretty(value)?;
    data.push(b'\n');
    atomic(&Path::new(DIR).join(name), &data)
}

pub(crate) fn trust_path() -> Result<PathBuf> {
    if git_root()?.is_some() {
        let dir = output(git().args(["rev-parse", "--absolute-git-dir"]))?;
        let dir =
            Path::new(std::str::from_utf8(&dir)?.trim_end_matches(['\r', '\n'])).canonicalize()?;
        return Ok(dir.join("be4fter-command-approval"));
    }
    // Downloaded project files cannot grant permission to run a command.
    let state = std::env::var_os(if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "XDG_STATE_HOME"
    })
    .map(PathBuf::from)
    .filter(|p| p.is_absolute())
    .or_else(|| std::env::home_dir().map(|p| p.join(".local/state")))
    .context("no user state directory for local command approval")?;
    let root = std::env::current_dir()?.canonicalize()?;
    let key = Sha256::digest(root.as_os_str().as_encoded_bytes());
    Ok(state.join("be4fter/approvals").join(format!("{key:x}")))
}

pub type ScriptHashes = std::collections::BTreeMap<String, String>;
const SCRIPT_BASELINE: &str = "local/approved-scripts.json";

fn approval_digest(plan: &Blueprint, baseline: &ScriptHashes) -> Result<Vec<u8>> {
    let encoded = if plan.requirements.iter().any(|r| r.sensitive) {
        serde_json::to_vec(&(plan, baseline))?
    } else {
        serde_json::to_vec(plan)?
    };
    Ok(Sha256::digest(encoded).to_vec())
}

pub fn trust_checks(plan: &Blueprint) -> Result<()> {
    if plan.requirements.iter().any(|r| !r.checks.is_empty()) {
        let baseline = script_hashes(plan)?;
        write(SCRIPT_BASELINE, &baseline)?;
        atomic(&trust_path()?, &approval_digest(plan, &baseline)?)?;
    }
    Ok(())
}

pub fn local_approval(plan: &Blueprint) -> Result<Option<ScriptHashes>> {
    let mut baseline = ScriptHashes::new();
    if plan.requirements.iter().all(|r| r.checks.is_empty()) {
        return Ok(Some(baseline));
    }
    let path = trust_path()?;
    ordinary_path(&path)?;
    if !path.try_exists()? {
        return Ok(None);
    }
    if plan.requirements.iter().any(|r| r.sensitive) {
        if !Path::new(DIR).join(SCRIPT_BASELINE).try_exists()? {
            return Ok(None);
        }
        baseline = read(SCRIPT_BASELINE)?;
    }
    Ok((fs::read(path)? == approval_digest(plan, &baseline)?).then_some(baseline))
}

pub fn checks_trusted(plan: &Blueprint) -> Result<bool> {
    Ok(local_approval(plan)?.is_some())
}

fn script_paths(argv: &[String]) -> impl Iterator<Item = String> + '_ {
    let npm = argv
        .first()
        .is_some_and(|s| matches!(s.as_str(), "npm" | "npm.cmd"));
    argv.iter()
        .map(String::as_str)
        .chain(npm.then_some("package.json"))
        .map(|s| {
            let s = if cfg!(windows) {
                s.replace('\\', "/")
            } else {
                s.to_owned()
            };
            s.trim_start_matches("./").to_owned()
        })
        .filter(|s| crate::files::valid_relative(s) && !crate::files::excluded(s))
}

fn script_hash(name: &str) -> Result<Option<String>> {
    let path = Path::new(name);
    if !path.is_file() {
        return Ok(None);
    }
    ordinary_path(path)?;
    Ok(Some(format!("{:x}", crate::files::file_hash(name)?)))
}

fn script_hashes(plan: &Blueprint) -> Result<ScriptHashes> {
    let mut scripts = ScriptHashes::new();
    for req in &plan.requirements {
        scripts.extend(requirement_scripts(req)?);
    }
    Ok(scripts)
}

pub fn requirement_scripts(req: &Requirement) -> Result<ScriptHashes> {
    let mut hashes = ScriptHashes::new();
    for name in req.checks.iter().flat_map(|args| script_paths(args)) {
        if let Some(hash) = script_hash(&name)? {
            hashes.insert(name, hash);
        }
    }
    Ok(hashes)
}

pub fn sensitive_check(argv: &[String], before: &ScriptHashes) -> Result<()> {
    for name in script_paths(argv) {
        ensure!(
            before.get(&name) == script_hash(&name)?.as_ref(),
            "sensitive check input changed: {name}; review the script and run be4fter approve REASON"
        );
    }
    Ok(())
}

pub fn warn_script_changes(plan: &Blueprint) -> Result<()> {
    if !Path::new(".be4fter/local/approved-scripts.json").try_exists()? {
        eprintln!(
            "Existing approval has no script baseline. Review the commands and reconfirm with approve."
        );
        return Ok(());
    }
    let before: std::collections::BTreeMap<String, String> = read("local/approved-scripts.json")?;
    let after = script_hashes(plan)?;
    for path in before
        .keys()
        .chain(after.keys())
        .collect::<std::collections::BTreeSet<_>>()
    {
        if before.get(path) != after.get(path) {
            eprintln!("Warning: approved check input changed: {path}");
        }
    }
    Ok(())
}

fn seed(name: &str, data: &impl Serialize) -> Result<()> {
    if !Path::new(DIR).join(name).try_exists()? {
        write(name, data)?;
    }
    Ok(())
}

fn seed_file(path: &str, bytes: &[u8]) -> Result<()> {
    let path = Path::new(path);
    ordinary_path(path)?;
    if path.try_exists()? {
        ensure!(path.is_file(), "expected a file at {}", path.display());
    } else {
        atomic(path, bytes)?;
    }
    Ok(())
}

pub fn decision(note: &str, task: Option<&str>) -> Result<()> {
    ensure!(!note.trim().is_empty(), "supply a decision");
    let path = Path::new(".be4fter/local/decisions.jsonl");
    ordinary_path(path)?;
    let mut data = fs::read(path)?;
    data.extend(serde_json::to_vec(
        &json!({"time":now(), "decision":note, "task":task}),
    )?);
    data.push(b'\n');
    atomic(path, &data)
}

fn detect() -> Result<Value> {
    let mut stack = vec![];
    let mut commands = vec![];
    for (manifest, tech, checks) in [
        ("Cargo.toml", "Rust", &["cargo test", "cargo build"][..]),
        ("pubspec.yaml", "Dart/Flutter", &["dart analyze"][..]),
        ("go.mod", "Go", &["go test ./..."][..]),
        ("pyproject.toml", "Python", &[][..]),
    ] {
        if Path::new(manifest).is_file() {
            stack.push(tech);
            commands.extend(checks.iter().map(|s| s.to_string()));
        }
    }
    if Path::new("package.json").is_file() {
        stack.push("Node.js");
        ordinary_path(Path::new("package.json"))?;
        let pkg: Value =
            serde_json::from_slice(&fs::read("package.json")?).context("invalid package.json")?;
        for script in ["test", "build", "lint", "check"] {
            if pkg["scripts"][script].is_string() {
                commands.push(format!("npm run {script}"));
            }
        }
    }
    let entries: Vec<_> = fs::read_dir(".")?
        .map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<std::io::Result<_>>()?;
    let mut directories: Vec<_> = entries
        .iter()
        .filter(|n| !n.starts_with('.') && !crate::files::excluded(n) && Path::new(n).is_dir())
        .collect();
    directories.sort();
    let mut docs: Vec<_> = entries
        .iter()
        .filter(|n| {
            n.to_ascii_lowercase().starts_with("readme")
                || matches!(n.as_str(), "docs" | "AGENTS.md" | "CLAUDE.md" | "GEMINI.md")
        })
        .collect();
    docs.sort();
    let mut readme_heading = None;
    for doc in &docs {
        let path = Path::new(doc);
        if doc.to_ascii_lowercase().starts_with("readme")
            && path.is_file()
            && ordinary_path(path).is_ok()
        {
            use std::io::Read;
            let mut prefix = Vec::new();
            File::open(path)?.take(8192).read_to_end(&mut prefix)?;
            readme_heading = String::from_utf8_lossy(&prefix)
                .lines()
                .find(|s| !s.trim().is_empty())
                .map(|s| s.chars().take(200).collect::<String>());
            break;
        }
    }
    let changes = if git_root()?.is_some() {
        Some(
            output(git().args(["status", "--porcelain", "--untracked-files=normal"]))?
                .split(|&b| b == b'\n')
                .filter(|s| !s.is_empty())
                .count(),
        )
    } else {
        None
    };
    Ok(
        json!({"stack":stack, "directories":directories, "suggested_checks":commands, "documentation":docs, "readme_heading":readme_heading, "git_status_entries":changes}),
    )
}

const MARKER: &str = "<!-- be4fter:start -->";
pub(crate) const INSTRUCTIONS: &str = "<!-- be4fter:start -->\n## Be4fter\n\nUse be4fter context to resume the active task. See .agents/skills/be4fter/SKILL.md for the project workflow. Review the blueprint and its verification commands with the user before recording approval. Run before and after around task edits, then check and report against the approved requirements. Ask before applying a checkpoint restore.\n<!-- be4fter:end -->\n";

fn append_section(path: &Path, markers: &[&str], section: &str) -> Result<()> {
    ordinary_path(path)?;
    let mut text = if path.try_exists()? {
        fs::read_to_string(path)?
    } else {
        String::new()
    };
    if !text.lines().any(|line| markers.contains(&line)) {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.push_str(section);
        atomic(path, text.as_bytes())?;
    }
    Ok(())
}

pub(crate) const CLAUDE_SKILL: &[u8] = b"---\nname: be4fter\ndescription: Resume project work and check release readiness with the Be4fter CLI.\n---\n\nRead the project's `.agents/skills/be4fter/SKILL.md` and follow its instructions, starting with `be4fter context`.\n";

fn import_agent_instructions(file: &str) -> Result<()> {
    let path = Path::new(file);
    if path.is_file() && path.canonicalize()? == Path::new("AGENTS.md").canonicalize()? {
        return Ok(());
    }
    ordinary_path(path)?;
    let original = if path.try_exists()? {
        fs::read_to_string(path)?
    } else {
        String::new()
    };
    if !original
        .lines()
        .any(|line| matches!(line, "@AGENTS.md" | "@./AGENTS.md"))
    {
        write(&format!("local/owned-{file}.json"), &original)?;
    }
    append_section(path, &["@AGENTS.md", "@./AGENTS.md"], "@AGENTS.md\n")
}

pub fn init(goal: Option<&str>, mode: Option<&str>, agents: &[&str]) -> Result<()> {
    let config = Config {
        mode: mode.unwrap_or("auto").into(),
        ..Config::default()
    };
    ensure!(
        matches!(
            config.mode.as_str(),
            "auto" | "quick" | "standard" | "strict"
        ),
        "mode must be auto, quick, standard or strict"
    );
    if let Some(g) = goal {
        ensure!(!g.trim().is_empty(), "supply a non-empty goal");
    }
    let mut plan = Blueprint::default();
    let mut tasks = Vec::new();
    if let Some(goal) = goal {
        plan.goal = goal.into();
        plan.requirements.push(Requirement {
            id: "R001".into(),
            title: goal.into(),
            criterion: goal.into(),
            inputs: vec![],
            checks: vec![],
            sensitive: false,
        });
        tasks.push(Task {
            id: "T001".into(),
            title: goal.into(),
            requirements: vec!["R001".into()],
            status: Phase::Pending,
            depends_on: vec![],
            reason: None,
        });
    }
    let detection = detect()?;
    seed("blueprint.json", &plan)?;
    seed("tasks.json", &tasks)?;
    seed("config.json", &config)?;
    seed("approvals.json", &Vec::<Approval>::new())?;
    seed("local/verification.json", &json!({}))?;
    write("local/state.json", &detection)?;
    seed_file(".be4fter/local/decisions.jsonl", b"")?;
    seed_file(
        ".agents/skills/be4fter/SKILL.md",
        include_bytes!("../skills/be4fter/SKILL.md"),
    )?;
    append_section(Path::new(".be4fter/.gitignore"), &["/local/"], "/local/\n")?;
    append_section(Path::new("AGENTS.md"), &[MARKER], INSTRUCTIONS)?;
    if agents.contains(&"claude") {
        import_agent_instructions("CLAUDE.md")?;
        seed_file(".claude/skills/be4fter/SKILL.md", CLAUDE_SKILL)?;
    }
    if agents.contains(&"gemini") {
        import_agent_instructions("GEMINI.md")?;
    }
    println!(
        "Be4fter initialized in {}\nDetected: {}\nEdit .be4fter/blueprint.json and tasks.json, then review with be4fter plan.",
        std::env::current_dir()?.display(),
        detection
    );
    Ok(())
}
