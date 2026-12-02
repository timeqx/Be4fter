use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::{TempDir, tempdir};

struct Repo(TempDir, TempDir);
impl Repo {
    fn new(git: bool) -> Self {
        let repo = Self(tempdir().unwrap(), tempdir().unwrap());
        if git {
            repo.git(&["init", "-q"]);
        }
        repo
    }
    fn path(&self) -> &Path {
        self.0.path()
    }
    fn file(&self, path: &str) -> PathBuf {
        self.path().join(path)
    }
    fn put(&self, name: &str, data: impl AsRef<[u8]>) {
        fs::write(self.file(name), data).unwrap();
    }
    fn get(&self, name: &str) -> Vec<u8> {
        fs::read(self.file(name)).unwrap()
    }
    fn command(&self, name: &str, args: &[&str]) -> Command {
        let mut cmd = Command::new(name);
        cmd.args(args)
            .current_dir(self.path())
            .env(
                if cfg!(windows) {
                    "LOCALAPPDATA"
                } else {
                    "XDG_STATE_HOME"
                },
                self.1.path().canonicalize().unwrap(),
            )
            .env("GIT_CONFIG_GLOBAL", self.file(".missing-gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE");
        cmd
    }
    fn cmd(&self, name: &str, args: &[&str]) -> Output {
        self.command(name, args).output().unwrap()
    }
    fn cli(&self, args: &[&str], code: i32) -> String {
        let out = self.cmd(env!("CARGO_BIN_EXE_be4fter"), args);
        let msg = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.code(), Some(code), "{args:?}\n{msg}");
        msg
    }
    fn git(&self, args: &[&str]) -> Vec<u8> {
        let out = self.cmd("git", args);
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    }
    fn init(&self) {
        self.cli(&["init", "--goal", "Greet the reader"], 0);
    }
    fn plan(&self) -> Value {
        serde_json::from_slice(&self.get(".be4fter/blueprint.json")).unwrap()
    }
    fn set_plan(&self, p: &Value) {
        self.put(".be4fter/blueprint.json", serde_json::to_vec(p).unwrap());
    }
}

#[test]
fn quick_handoff_returns_the_task_and_finishes_with_readiness() {
    let r = Repo::new(true);
    r.init();
    let mut plan = r.plan();
    plan["requirements"][0]["checks"] = json!([[env!("CARGO_BIN_EXE_be4fter"), "--version"]]);
    r.set_plan(&plan);
    r.cli(&["before"], 2);
    r.cli(&["approve", "Reviewed version check"], 0);
    let start = r.cli(&["before"], 0);
    assert!(start.contains("Current task: T001") && start.contains("Before T001"));
    let done = r.cli(&["after"], 0);
    assert!(done.contains("After T001") && done.contains("Release: ready"));
    assert!(!done.contains("Running") && r.cli(&["report"], 0).contains("--version"));
    assert!(!r.cli(&["after"], 0).contains("Running"));
    r.cli(&["task", "add", "Another task"], 0);
    assert!(r.cli(&["before"], 2).contains("specify a task ID"));
}

#[test]
fn read_only_handoffs_share_the_existing_checkout_lock() {
    let r = Repo::new(true);
    r.init();
    let path = r.file(".git/be4fter-command-approval.operation-lock");
    let lock = fs::File::open(&path).unwrap();
    lock.try_lock_shared().unwrap();
    assert!(r.cli(&["context"], 0).contains("R001"));
    assert!(
        r.cli(&["approve", "Wait"], 2)
            .contains("another Be4fter operation")
    );
    drop(lock);
    r.cli(&["approve", "Proceed"], 0);
}

#[test]
fn sensitive_npm_scripts_are_checked_between_commands() {
    let r = Repo::new(true);
    r.init();
    r.put("source", "kept");
    r.put("package.json", r#"{"scripts":{"test":"node test.js"}}"#);
    r.put("test.js", "require('fs').writeFileSync('second-ran','yes')");
    r.put(
        "prepare.cjs",
        "require('fs').appendFileSync('package.json', ' ')",
    );
    let mut plan = r.plan();
    let req = &mut plan["requirements"][0];
    req["checks"] = json!([["node", "prepare.cjs"], ["npm", "test"]]);
    req["inputs"] = json!(["source"]);
    req["sensitive"] = json!(true);
    r.set_plan(&plan);
    r.cli(&["approve", "Reviewed both commands"], 0);
    assert!(
        r.cli(&["check"], 2)
            .contains("sensitive check input changed: package.json")
    );
    assert!(!r.file("second-ran").exists());
}

#[cfg(unix)]
#[test]
fn incremental_checkpoint_preserves_quoted_names_and_mode_changes() {
    use std::os::unix::fs::PermissionsExt;
    let r = Repo::new(true);
    let name = "two \"lines\nreadme";
    r.put(name, b"exact\r\n");
    r.init();
    fs::set_permissions(r.file(name), fs::Permissions::from_mode(0o755)).unwrap();
    r.cli(&["checkpoint", "mode changed"], 0);
    assert_eq!(
        r.git(&["show", &format!("refs/worktree/be4fter/cp-002:{name}")]),
        b"exact\r\n"
    );
    assert!(
        r.git(&["ls-tree", "-z", "refs/worktree/be4fter/cp-002", "--", name])
            .starts_with(b"100755 blob ")
    );
}

#[test]
fn large_context_exposes_omissions_and_full_constraints() {
    let r = Repo::new(false);
    r.init();
    let mut plan = r.plan();
    plan["constraints"] = json!(
        (0..18)
            .map(|i| format!("constraint-{i} {}", "x".repeat(900)))
            .collect::<Vec<_>>()
    );
    r.set_plan(&plan);
    let tasks: Vec<_>=(1..=20).map(|i|json!({"id":format!("T{i:03}"),"title":"Waiting","status":"blocked","requirements":["R001"],"reason":"waiting ".repeat(300)})).collect();
    r.put(".be4fter/tasks.json", serde_json::to_vec(&tasks).unwrap());
    let compact = r.cli(&["context", "T020"], 0);
    assert!(
        compact.len() < 2400
            && compact.contains("20 blocked, 18 constraints")
            && compact.contains("Blocked: T020")
    );
    assert!(!compact.contains("constraint-17") && !compact.contains("Blocked: T010"));
    let full = r.cli(&["context", "T020", "--full"], 0);
    assert!(
        full.contains("constraint-17")
            && full.contains("Blocked: T010")
            && full.contains(&"x".repeat(900))
    );
}

#[test]
fn sensitive_checks_require_fresh_checkout_approval() {
    let r = Repo::new(true);
    r.init();
    r.put("source", "same");
    let mut plan = r.plan();
    let req = &mut plan["requirements"][0];
    req["inputs"] = json!(["source"]);
    req["checks"] = json!([["node", "check.js"]]);
    req["sensitive"] = json!(true);
    r.set_plan(&plan);
    r.put("check.js", "console.log('first')");
    r.cli(&["approve", "Reviewed script"], 0);
    r.cli(&["before"], 0);
    r.cli(&["check", "--requirement", "R001"], 0);
    r.put("check.js", "require('fs').writeFileSync('ran','yes')");
    assert!(r.cli(&["status", "--json"], 0).contains("stale"));
    for args in [
        &["after"][..],
        &["check", "--stale"],
        &["check", "--requirement", "R001"],
        &["check"],
    ] {
        assert!(r.cli(args, 2).contains("sensitive check input changed"));
        assert!(!r.file("ran").exists());
    }
    let baseline = r.get(".be4fter/local/approved-scripts.json");
    r.put(".be4fter/local/approved-scripts.json", "{}");
    assert!(r.cli(&["after"], 2).contains("local approval"));
    r.put(".be4fter/local/approved-scripts.json", baseline);
    r.cli(&["approve", "Reviewed revised script"], 0);
    assert!(r.cli(&["status", "--json"], 0).contains("stale"));
    r.cli(&["after"], 0);
    assert_eq!(r.get("ran"), b"yes");
}

#[test]
fn incremental_checkpoints_capture_same_size_edits_deletions_and_raw_bytes() {
    let r = Repo::new(true);
    r.put("two words", "aa");
    r.put("gone", "keep history");
    r.init();
    let tree = |id: &str| r.git(&["rev-parse", &format!("refs/worktree/be4fter/{id}^{{tree}}")]);
    r.cli(&["checkpoint", "unchanged"], 0);
    assert_eq!(tree("cp-001"), tree("cp-002"));
    let mtime = fs::metadata(r.file("two words"))
        .unwrap()
        .modified()
        .unwrap();
    r.put("two words", "bb");
    fs::File::options()
        .write(true)
        .open(r.file("two words"))
        .unwrap()
        .set_modified(mtime)
        .unwrap();
    fs::remove_file(r.file("gone")).unwrap();
    r.put("raw.bin", [0, 255, 13, 10]);
    r.cli(&["checkpoint", "delta"], 0);
    assert_ne!(tree("cp-002"), tree("cp-003"));
    assert_eq!(
        r.git(&["show", "refs/worktree/be4fter/cp-003:two words"]),
        b"bb"
    );
    assert_eq!(
        r.git(&["show", "refs/worktree/be4fter/cp-003:raw.bin"]),
        [0, 255, 13, 10]
    );
    assert!(
        r.git(&["ls-tree", "refs/worktree/be4fter/cp-003", "gone"])
            .is_empty()
    );
    assert_eq!(
        r.git(&["show", "refs/worktree/be4fter/cp-001:gone"]),
        b"keep history"
    );
}

#[test]
fn checkpoint_restore_preserves_staging_binary_data_and_ignored_files() {
    let r = Repo::new(true);
    r.put(".gitignore", "private/\nignored.txt\n");
    r.put("a.txt", "staged\n");
    r.git(&["add", "a.txt"]);
    r.git(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.invalid",
        "commit",
        "-qm",
        "initial",
    ]);
    let head = r.git(&["rev-parse", "HEAD"]);
    r.put("a.txt", "new staged content\n");
    r.git(&["add", "a.txt"]);
    r.put("a.txt", "unstaged\r\n");
    r.put("saved file.bin", [0, 0xff, 13, 10]);
    r.put("ignored.txt", "ignored before");
    r.git(&["add", "-f", "ignored.txt"]);
    r.put(".env.local", "sensitive");
    let index = r.get(".git/index");
    r.init();
    let tree = r.git(&[
        "ls-tree",
        "-r",
        "--name-only",
        "refs/worktree/be4fter/cp-001",
    ]);
    let names = String::from_utf8(tree).unwrap();
    assert!(names.contains("saved file.bin"));
    assert!(
        !names.contains("ignored.txt")
            && !names.contains(".env.local")
            && !names.contains(".be4fter/")
    );
    r.put("a.txt", "later\n");
    fs::remove_file(r.file("saved file.bin")).unwrap();
    r.put("new file", "created later");
    r.put(".env.local", "changed secret");
    r.put("ignored.txt", "changed private");
    assert!(r.cli(&["diff", "cp-001"], 0).contains("later"));
    let preview = r.cli(&["restore", "cp-001", "--preview"], 0);
    for action in ["create", "remove", "replace"] {
        assert!(preview.contains(action));
    }
    assert_eq!(r.get("a.txt"), b"later\n");
    r.cli(&["restore", "cp-001", "--apply"], 0);
    assert_eq!(r.get("a.txt"), b"unstaged\r\n");
    assert_eq!(r.get("saved file.bin"), [0, 0xff, 13, 10]);
    assert!(!r.file("new file").exists());
    assert_eq!(r.get(".env.local"), b"changed secret");
    assert_eq!(r.get("ignored.txt"), b"changed private");
    assert_eq!(head, r.git(&["rev-parse", "HEAD"]));
    assert_eq!(index, r.get(".git/index"));
    r.cli(&["restore", "cp-002", "--apply"], 0);
    assert_eq!(r.get("new file"), b"created later");
}

#[test]
fn restore_refuses_newly_ignored_destinations_and_prunes_refs() {
    let r = Repo::new(true);
    r.put("file", "original");
    r.init();
    r.put(".gitignore", "file\n");
    r.put("file", "now private");
    r.cli(&["restore", "cp-001", "--apply"], 2);
    assert_eq!(r.get("file"), b"now private");
    assert!(!r.cli(&["history"], 0).contains("cp-002"));
    r.put(
        ".be4fter/config.json",
        br#"{"mode":"auto","keep_checkpoints":2}"#,
    );
    r.cli(&["checkpoint", "second"], 0);
    r.cli(&["checkpoint", "third"], 0);
    let history = r.cli(&["history"], 0);
    assert!(
        history.contains("cp-003") && history.contains("cp-002") && !history.contains("cp-001")
    );
    r.cli(&["restore", "cp-001", "--preview"], 2);
}

#[test]
fn agent_setup_upgrades_an_existing_project_and_preserves_owner_instructions() {
    let r = Repo::new(true);
    r.init();
    assert!(!r.file("CLAUDE.md").exists() && !r.file("GEMINI.md").exists());
    let plan = r.get(".be4fter/blueprint.json");
    r.put("CLAUDE.md", "Owner rules\r\n");
    r.put("GEMINI.md", "@./AGENTS.md\r\nOwner rules\r\n");
    let args = ["init", "--agent", "claude", "--agent", "gemini"];
    r.cli(&args, 0);
    let claude = r.get("CLAUDE.md");
    assert!(claude.starts_with(b"Owner rules\r\n"));
    assert_eq!(
        String::from_utf8_lossy(&claude)
            .matches("@AGENTS.md")
            .count(),
        1
    );
    assert_eq!(r.get("GEMINI.md"), b"@./AGENTS.md\r\nOwner rules\r\n");
    let skill = ".claude/skills/be4fter/SKILL.md";
    let native = String::from_utf8(r.get(skill)).unwrap();
    assert!(native.contains("name: be4fter") && native.contains(".agents/skills/be4fter/SKILL.md"));
    r.put(skill, "Owner's custom skill");
    r.cli(&args, 0);
    assert_eq!(r.get(skill), b"Owner's custom skill");
    assert_eq!(r.get("CLAUDE.md"), claude);
    assert_eq!(r.get(".be4fter/blueprint.json"), plan);
    assert!(r.cli(&["context"], 0).contains("R001"));
    fs::remove_file(r.file(skill)).unwrap();
    fs::create_dir(r.file(skill)).unwrap();
    assert!(r.cli(&args, 2).contains("expected a file"));
    assert!(r.file(skill).is_dir());
}

#[test]
fn shared_agents_use_the_default_layout_and_invalid_names_are_rejected() {
    let r = Repo::new(false);
    assert!(
        r.cli(&["init", "--agent", "unknown"], 2)
            .contains("--agent")
    );
    assert!(!r.file("AGENTS.md").exists());
    for name in ["codex", "opencode", "cursor", "copilot"] {
        r.cli(&["init", "--agent", name], 0);
    }
    assert!(r.file("AGENTS.md").is_file() && r.file(".agents/skills/be4fter/SKILL.md").is_file());
    assert!(!r.file(".claude").exists() && !r.file("GEMINI.md").exists());
}

#[cfg(unix)]
#[test]
fn agent_setup_respects_shared_instruction_symlinks_and_refuses_external_writes() {
    use std::os::unix::fs::symlink;
    let r = Repo::new(false);
    r.init();
    symlink("AGENTS.md", r.file("CLAUDE.md")).unwrap();
    r.cli(&["init", "--agent", "claude"], 0);
    assert!(r.file("CLAUDE.md").is_symlink());
    let external = r.1.path().join("external.md");
    fs::write(&external, "Owner rules").unwrap();
    symlink(&external, r.file("GEMINI.md")).unwrap();
    r.cli(&["init", "--agent", "gemini"], 2);
    assert_eq!(fs::read(external).unwrap(), b"Owner rules");
}

#[test]
fn dependencies_memory_and_targeted_checks_work_across_sessions() {
    let r = Repo::new(false);
    r.init();
    r.put("input", "one");
    let mut p = r.plan();
    p["requirements"][0]["checks"] = json!([[env!("CARGO_BIN_EXE_be4fter"), "--version"]]);
    p["requirements"][0]["inputs"] = json!(["input"]);
    r.set_plan(&p);
    r.cli(&["task", "add", "Finish"], 0);
    r.cli(&["task", "depend", "T002", "T001"], 0);
    r.cli(&["task", "depend", "T001", "T002"], 2);
    r.cli(&["approve", "test"], 0);
    r.cli(&["before", "T002"], 2);
    r.cli(&["task", "block", "T001", "Waiting on fixture"], 0);
    assert!(r.cli(&["context"], 0).contains("Waiting on fixture"));
    r.cli(&["task", "reopen", "T001"], 0);
    r.cli(&["remember", "T001", "See input"], 0);
    r.cli(&["decide", "Keep local"], 0);
    assert!(r.cli(&["context", "T001"], 0).contains("See input"));
    assert!(!r.cli(&["context", "T002"], 0).contains("See input"));
    r.cli(&["before", "T001"], 0);
    assert!(!r.cli(&["after", "T001"], 0).contains("Running ["));
    r.cli(&["before", "T002"], 0);
    assert!(r.cli(&["after", "T002"], 0).contains("Running ["));
    r.put("input", "two");
    assert!(r.cli(&["context"], 0).contains("stale R001"));
    r.cli(&["check", "--requirement", "missing"], 2);
    assert!(r.cli(&["check", "--stale"], 0).contains("R001 [pass]"));
    assert!(!r.cli(&["check", "--stale"], 0).contains("Running ["));
    r.cli(&["check", "--requirement", "R001"], 0);
    r.cli(&["task", "reopen", "T002"], 0);
    r.cli(&["task", "cancel", "T002", "superseded"], 0);
    r.cli(&["before", "T002"], 2);
    r.cli(&["task", "reopen", "T002"], 0);
    r.cli(&["task", "skip", "T002", "deferred"], 0);
}

#[test]
fn selective_restore_protects_neighboring_changes_and_stage() {
    let r = Repo::new(true);
    fs::create_dir(r.file("src")).unwrap();
    r.put("src/file", "old");
    r.put("src2", "keep");
    r.init();
    r.put("src/file", "new");
    r.put("src/extra", "extra");
    r.put("src2", "keep this edit");
    r.git(&["add", "src/file"]);
    let index = r.get(".git/index");
    let preview = r.cli(&["restore", "cp-001", "--file", "src", "--preview"], 0);
    assert!(preview.contains("src/file") && !preview.contains("src2"));
    r.cli(&["restore", "cp-001", "--apply", "--file", "src/file"], 0);
    assert_eq!(r.get("src/file"), b"old");
    assert!(r.file("src/extra").exists());
    r.cli(&["restore", "cp-001", "--file", "src", "--apply"], 0);
    assert!(!r.file("src/extra").exists());
    assert_eq!(r.get("src2"), b"keep this edit");
    assert_eq!(index, r.get(".git/index"));
    r.cli(&["restore", "cp-001", "--file", "../src", "--apply"], 2);
}

#[test]
fn milestones_archive_evidence_and_restart_as_a_draft() {
    let r = Repo::new(false);
    r.init();
    let mut p = r.plan();
    p["requirements"][0]["checks"] = json!([[env!("CARGO_BIN_EXE_be4fter"), "--version"]]);
    r.set_plan(&p);
    r.cli(&["approve", "Reviewed test"], 0);
    r.cli(&["milestone", "archive"], 2);
    r.cli(&["before", "T001"], 0);
    r.cli(&["after", "T001"], 0);
    let status: Value = serde_json::from_str(&r.cli(&["status", "--json"], 0)).unwrap();
    assert_eq!(status["ready"], true);
    assert!(r.cli(&["audit"], 0).contains("Criterion: Greet the reader"));
    r.cli(&["milestone", "archive"], 0);
    r.cli(&["milestone", "archive"], 0);
    r.cli(&["milestone", "start", "../bad"], 2);
    r.cli(&["milestone", "start", "v0.3.0"], 0);
    assert_eq!(r.plan()["goal"], "v0.3.0");
    assert!(r.plan()["requirements"].as_array().unwrap().is_empty());
    assert!(r.file(".be4fter/milestones/archive-initial.json").is_file());
    assert!(
        r.file(".be4fter/local/milestones/archive-initial.json")
            .is_file()
    );
    assert_eq!(r.get(".be4fter/approvals.json"), b"[]\n");
}

#[test]
fn maintenance_keeps_owner_files_and_project_history() {
    let r = Repo::new(true);
    r.put("AGENTS.md", "Original rules\r\n");
    r.put("CLAUDE.md", "Use these instructions");
    r.cli(
        &[
            "init", "--goal", "Greet", "--agent", "claude", "--agent", "gemini",
        ],
        0,
    );
    r.cli(&["doctor"], 0);
    assert!(r.cli(&["history", "--limit", "0"], 0).is_empty());
    r.put("test.txt", "new");
    assert!(r.cli(&["diff", "--stat"], 0).contains("test.txt"));
    r.put(".agents/skills/be4fter/SKILL.md", "Owner skill");
    assert!(r.cli(&["upgrade"], 0).contains("Preserved"));
    r.cli(&["uninstall"], 0);
    assert!(r.file(".be4fter/tasks.json").is_file());
    r.cli(&["uninstall", "--apply"], 0);
    assert!(!r.file(".be4fter").exists() && r.file(".be4fter-retired").is_dir());
    assert_eq!(r.get("AGENTS.md"), b"Original rules\r\n");
    assert_eq!(r.get("CLAUDE.md"), b"Use these instructions");
    assert_eq!(r.get(".agents/skills/be4fter/SKILL.md"), b"Owner skill");
    assert!(!r.file("GEMINI.md").exists());
}

#[test]
fn check_output_is_bounded_and_script_changes_are_visible() {
    let r = Repo::new(false);
    r.init();
    r.put("check.js", "console.log('x'.repeat(10000)+'TAIL')");
    let mut p = r.plan();
    p["requirements"][0]["checks"] = json!([["node", "check.js"]]);
    r.set_plan(&p);
    r.put(
        ".be4fter/config.json",
        br#"{"mode":"auto","keep_checkpoints":20,"check_output_bytes":128,"check_timeout_secs":2}"#,
    );
    r.cli(&["approve", "Review script"], 0);
    let result = r.cli(&["check", "--requirement", "R001"], 0);
    assert!(result.contains("TAIL") && result.contains("[truncated]") && result.len() < 1000);
    r.put("check.js", "setTimeout(()=>{},60000)");
    let started = std::time::Instant::now();
    let result = r.cli(&["check", "--requirement", "R001"], 1);
    assert!(
        result.contains("timed out") && result.contains("approved check input changed: check.js")
    );
    assert!(started.elapsed().as_secs() < 20);
}

#[test]
fn legacy_v01_files_and_local_approval_survive_an_upgrade() {
    let r = Repo::new(true);
    r.init();
    let mut plan = r.plan();
    plan["requirements"][0]["checks"] = json!([[env!("CARGO_BIN_EXE_be4fter"), "--version"]]);
    r.set_plan(&plan);
    r.put(
        ".be4fter/tasks.json",
        br#"[{"id":"T001","title":"Legacy task","requirements":["R001"],"status":"pending"}]"#,
    );
    r.put(
        ".be4fter/config.json",
        br#"{"mode":"strict","keep_checkpoints":2}"#,
    );
    r.cli(&["approve", "Existing checkout"], 0);
    fs::remove_file(r.file(".be4fter/local/approved-scripts.json")).unwrap();
    let approvals = r.get(".be4fter/approvals.json");
    let trust = r.get(".git/be4fter-command-approval");
    assert_eq!(trust.len(), 32);
    r.cli(&["init"], 0);
    r.cli(&["upgrade"], 0);
    assert_eq!(r.get(".be4fter/approvals.json"), approvals);
    assert_eq!(r.get(".git/be4fter-command-approval"), trust);
    r.cli(&["before", "T001"], 0);
    assert!(r.cli(&["after", "T001"], 0).contains("no script baseline"));
    let state: Value = serde_json::from_str(&r.cli(&["status", "--json"], 0)).unwrap();
    assert_eq!(state["ready"], true);
}

#[test]
fn interrupted_milestone_can_resume_only_the_named_transition() {
    let r = Repo::new(true);
    r.put("work.txt", "before");
    r.init();
    r.cli(&["approve", "Manual criterion"], 0);
    r.cli(&["before", "T001"], 0);
    r.cli(&["after", "T001"], 0);
    r.cli(&["review", "R001", "pass", "work.txt"], 0);
    r.cli(&["milestone", "archive"], 0);
    let archive = r.get(".be4fter/milestones/archive-initial.json");
    r.put(".be4fter/local/milestone-start.json", br#""v2""#);
    r.put(".be4fter/tasks.json", b"[]");
    assert!(r.cli(&["check"], 2).contains("interrupted"));
    r.cli(&["milestone", "start", "other"], 2);
    r.put(".be4fter/local/decisions.jsonl", "unarchived decision\n");
    assert!(
        r.cli(&["milestone", "start", "v2"], 2)
            .contains("decisions changed")
    );
    assert_eq!(
        r.get(".be4fter/local/decisions.jsonl"),
        b"unarchived decision\n"
    );
    r.put(".be4fter/local/decisions.jsonl", "");
    assert!(
        r.cli(&["milestone", "start", "v2"], 0)
            .contains("Started v2")
    );
    assert_eq!(r.get(".be4fter/milestones/archive-initial.json"), archive);
    assert!(!r.file(".be4fter/local/milestone-start.json").exists());
    r.put("work.txt", "after");
    r.cli(&["restore", "cp-001", "--file", "work.txt", "--apply"], 0);
    assert_eq!(r.get("work.txt"), b"before");
}

#[test]
fn scoped_command_evidence_tracks_real_exits_and_source_changes() {
    let r = Repo::new(false);
    r.put("AGENTS.md", "Owner rules\r\n");
    r.put("message", "hello");
    r.init();
    r.init();
    let agents = String::from_utf8(r.get("AGENTS.md")).unwrap();
    assert!(agents.starts_with("Owner rules\r\n"));
    assert_eq!(agents.matches("<!-- be4fter:start -->").count(), 1);
    let mut p = r.plan();
    // The test process itself is a portable child command with a real exit status.
    p["requirements"][0]["checks"] = json!([[env!("CARGO_BIN_EXE_be4fter"), "--version"]]);
    p["requirements"][0]["inputs"] = json!(["message"]);
    r.set_plan(&p);
    r.cli(&["before", "T001"], 2);
    r.cli(&["approve", "Owner approved the greeting"], 0);
    r.cli(&["before", "T001"], 0);
    r.cli(&["after", "T001"], 0);
    assert!(r.cli(&["check"], 0).contains("Release: ready"));
    r.put("unrelated", "another file");
    assert!(r.cli(&["status"], 0).contains("Release: ready"));
    r.put("message", "changed");
    assert!(r.cli(&["report"], 0).contains("[stale] R001"));
    p["requirements"][0]["checks"] = json!([["no-be4fter-test-command-exists"]]);
    r.set_plan(&p);
    assert!(r.cli(&["status"], 0).contains("draft"));
    r.cli(&["check"], 2);
    r.cli(&["approve", "Review revised check"], 0);
    assert!(r.cli(&["check"], 1).contains("[fail] R001"));
    let old: Value = serde_json::from_slice(&r.get(".be4fter/approvals.json")).unwrap();
    assert_eq!(old.as_array().unwrap().len(), 2);
    assert_ne!(old[0]["blueprint"], old[1]["blueprint"]);
}

#[test]
fn manual_completion_requires_a_review_and_fresh_artifact() {
    let r = Repo::new(false);
    r.put("source", "greeting");
    r.init();
    let mut p = r.plan();
    p["requirements"][0]["inputs"] = json!(["source"]);
    r.set_plan(&p);
    r.cli(&["approve", "Accepted"], 0);
    r.cli(&["before", "T001"], 0);
    r.cli(&["after", "T001"], 0);
    assert!(r.cli(&["check"], 1).contains("1/1 (100%)"));
    r.cli(&["review", "R001", "pass", "missing"], 2);
    r.put(
        "review.txt",
        "Observed the greeting in the signed-off build.",
    );
    r.cli(&["review", "R001", "fail", "review.txt"], 0);
    r.cli(&["check"], 1);
    r.cli(&["review", "R001", "pass", "review.txt"], 0);
    r.cli(&["check"], 0);
    r.put("review.txt", "revised observations");
    assert!(r.cli(&["report"], 0).contains("[stale] R001"));
    r.cli(&["decide", "Keep the greeting local"], 0);
    assert!(r.cli(&["report"], 0).contains("Keep the greeting local"));
}

#[test]
fn failed_task_and_invalid_plan_cannot_be_marked_ready() {
    let r = Repo::new(true);
    r.init();
    let mut p = r.plan();
    p["requirements"][0]["checks"] = json!([["missing-test-command"]]);
    r.set_plan(&p);
    r.cli(&["approve", "Acceptance"], 0);
    r.cli(&["before", "T001"], 0);
    r.cli(&["after", "T001"], 1);
    assert!(r.cli(&["next"], 0).contains("in progress"));
    r.put(
        ".be4fter/tasks.json",
        br#"[{"id":"T001","title":"x","requirements":["missing"],"status":"done"}]"#,
    );
    assert!(r.cli(&["status"], 0).contains("not ready"));
    r.cli(&["approve", "broken links"], 2);
}

#[cfg(unix)]
#[test]
fn symlink_collision_cannot_overwrite_an_external_file() {
    let r = Repo::new(true);
    r.put("file", "old");
    r.init();
    let outside = tempdir().unwrap();
    let other = outside.path().join("file");
    fs::write(&other, "external").unwrap();
    fs::remove_file(r.file("file")).unwrap();
    std::os::unix::fs::symlink(&other, r.file("file")).unwrap();
    r.cli(&["restore", "cp-001", "--apply"], 2);
    assert_eq!(fs::read(other).unwrap(), b"external");
}

#[test]
fn input_mutation_during_a_check_never_yields_a_pass() {
    let r = Repo::new(true);
    r.put("message", "before\n");
    r.put("edit.patch", "diff --git a/message b/message\n--- a/message\n+++ b/message\n@@ -1 +1 @@\n-before\n+after\n");
    r.init();
    let mut p = r.plan();
    p["requirements"][0]["checks"] = json!([["git", "apply", "edit.patch"]]);
    p["requirements"][0]["inputs"] = json!(["message"]);
    r.set_plan(&p);
    r.cli(&["approve", "Run the fixture"], 0);
    r.cli(&["before", "T001"], 0);
    assert!(
        r.cli(&["after", "T001"], 1)
            .contains("inputs changed during verification")
    );
    assert_eq!(r.get("message"), b"after\n");
    r.put("message", "before\n");
    assert!(r.cli(&["report"], 0).contains("[stale] R001"));
}

#[test]
fn concurrent_commands_preserve_state_and_modes_validate_scope() {
    let r = Repo::new(false);
    r.cli(&["init", "--goal", "Greet", "--mode", "strict"], 0);
    assert!(
        r.cli(&["approve", "Strict"], 2)
            .contains("at least one automated check")
    );
    let mut p = r.plan();
    p["requirements"][0]["checks"] = json!([[env!("CARGO_BIN_EXE_be4fter"), "--version"]]);
    r.set_plan(&p);
    r.cli(&["approve", "Strict"], 0);
    assert!(r.cli(&["before", "T001"], 2).contains("Git worktree"));
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .open(r.file(".be4fter/local/project.lock"))
        .unwrap();
    lock.lock().unwrap();
    assert!(
        r.cli(&["decide", "busy"], 2)
            .contains("another Be4fter operation")
    );
    drop(lock);
    r.cli(&["decide", "available"], 0);
    r.put(
        ".be4fter/config.json",
        br#"{"mode":"auto","keep_checkpoints":2}"#,
    );
    assert!(r.cli(&["status"], 0).contains("quick mode"));
    let mut second = p["requirements"][0].clone();
    second["id"] = json!("R002");
    p["requirements"].as_array_mut().unwrap().push(second);
    r.set_plan(&p);
    assert!(r.cli(&["status"], 0).contains("standard mode"));
}

#[test]
fn linked_worktrees_have_separate_checkpoint_sequences() {
    let r = Repo::new(true);
    r.put("source", "one");
    r.git(&["add", "source"]);
    r.git(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.invalid",
        "commit",
        "-qm",
        "first",
    ]);
    r.init();
    let other = Repo::new(false);
    r.git(&[
        "worktree",
        "add",
        "--detach",
        other.path().to_str().unwrap(),
        "HEAD",
    ]);
    other.put("source", "two");
    other.init();
    assert!(other.cli(&["history"], 0).contains("cp-001"));
    assert!(!other.cli(&["history"], 0).contains("cp-002"));
    other.cli(&["checkpoint", "Only in second worktree"], 0);
    assert!(!r.cli(&["history"], 0).contains("Only in second worktree"));
}

#[test]
fn cloned_scope_requires_local_approval_before_running_checks() {
    let original = Repo::new(true);
    original.init();
    let mut plan = original.plan();
    plan["requirements"][0]["checks"] = json!([[env!("CARGO_BIN_EXE_be4fter"), "--version"]]);
    original.set_plan(&plan);
    original.cli(&["approve", "Reviewed command"], 0);
    original.cli(&["before", "T001"], 0);
    original.git(&["add", "."]);
    original.git(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.invalid",
        "commit",
        "-qm",
        "plan",
    ]);
    let clone = Repo::new(false);
    clone.git(&[
        "clone",
        "--quiet",
        "--",
        original.path().to_str().unwrap(),
        ".",
    ]);
    clone.init();
    for args in [&["check"][..], &["after", "T001"][..]] {
        let out = clone.cli(args, 2);
        assert!(out.contains("local approval") && !out.contains("Running ["));
    }
    let approvals = clone.get(".be4fter/approvals.json");
    clone.cli(&["approve", "Reviewed this checkout"], 0);
    assert_eq!(approvals, clone.get(".be4fter/approvals.json"));
    assert!(clone.cli(&["after", "T001"], 0).contains("Running ["));
    clone.cli(&["check"], 0);
}

#[test]
fn add_commands_seed_and_link_without_discarding_an_approved_scope() {
    let r = Repo::new(false);
    r.cli(&["init"], 0);
    assert!(r.cli(&["status"], 0).contains("0/0 (0%)"));
    r.cli(&["task", "add", "No requirement yet"], 2);
    r.cli(&["requirement", "add", "Users can sign in"], 0);
    r.cli(&["task", "add", "Implement sign-in"], 0);
    r.cli(&["approve", "Reviewed sign-in"], 0);
    let approved = r.get(".be4fter/approvals.json");
    r.cli(&["requirement", "add", "Users can sign out"], 0);
    let saved_tasks = r.get(".be4fter/tasks.json");
    r.cli(&["task", "add", "Implement sign-out"], 2);
    r.cli(
        &["task", "add", "Implement sign-out", "--requirement", "R999"],
        2,
    );
    assert_eq!(saved_tasks, r.get(".be4fter/tasks.json"));
    r.cli(
        &["task", "add", "Implement sign-out", "--requirement", "R002"],
        0,
    );
    assert!(r.cli(&["plan"], 0).contains("Previous approved blueprint"));
    assert_eq!(approved, r.get(".be4fter/approvals.json"));
    let tasks: Value = serde_json::from_slice(&r.get(".be4fter/tasks.json")).unwrap();
    assert_eq!(tasks[1]["requirements"], json!(["R002"]));
}

#[test]
fn checkpoint_batches_large_trees_without_collecting_credentials() {
    let r = Repo::new(true);
    fs::create_dir(r.file("src")).unwrap();
    for i in 0..1024 {
        r.put(
            &format!("src/component-{i:04}.txt"),
            format!("component {i}"),
        );
    }
    for private in [
        ".env.production",
        ".npmrc",
        "src/credentials.json",
        "src/test.pem",
        "src/id_ed25519",
        "src/test.pfx",
        "src/test.key",
    ] {
        r.put(private, "fixture only");
        r.git(&["add", "-f", private]);
    }
    r.init();
    let tree = String::from_utf8(r.git(&[
        "ls-tree",
        "-r",
        "--name-only",
        "refs/worktree/be4fter/cp-001",
    ]))
    .unwrap();
    assert_eq!(
        tree.lines()
            .filter(|p| p.starts_with("src/component-"))
            .count(),
        1024
    );
    assert!(tree.lines().all(|p| p.starts_with("src/component-")
        || p == "AGENTS.md"
        || p == ".agents/skills/be4fter/SKILL.md"));
    let mut plan = r.plan();
    plan["requirements"][0]["checks"] = json!([[env!("CARGO_BIN_EXE_be4fter"), "--version"]]);
    r.set_plan(&plan);
    r.cli(&["approve", "Review inventory"], 0);
    r.cli(&["before"], 0);
    assert!(r.cli(&["after"], 0).contains("Release: ready"));
    r.put("src/component-1000.txt", "changed");
    assert!(r.cli(&["report"], 0).contains("[stale] R001"));
}

#[test]
fn interrupted_restore_keeps_a_recovery_point_and_detects_external_edits() {
    use std::{
        io::{BufRead, BufReader},
        process::Stdio,
        time::{Duration, Instant},
    };
    let r = Repo::new(true);
    for i in 0..40 {
        r.put(&format!("part-{i:02}"), "initial");
    }
    r.init();
    for i in 0..40 {
        r.put(&format!("part-{i:02}"), "updated");
    }
    let start_restore = || {
        let mut child = r
            .command(
                env!("CARGO_BIN_EXE_be4fter"),
                &["restore", "cp-001", "--apply"],
            )
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            assert!(
                lines.read_line(&mut line).unwrap() > 0,
                "restore stopped before its recovery point"
            );
            if line.contains("Before restoring cp-001") {
                break;
            }
        }
        (child, lines)
    };
    let (mut child, reader) = start_restore();
    let deadline = Instant::now() + Duration::from_secs(30);
    while r.get("part-00") != b"initial" {
        assert!(Instant::now() < deadline, "first file was never restored");
        std::thread::sleep(Duration::from_millis(2));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    drop(reader);
    assert_eq!(r.get("part-39"), b"updated");
    r.cli(&["restore", "cp-002", "--apply"], 0);
    for i in 0..40 {
        assert_eq!(r.get(&format!("part-{i:02}")), b"updated");
    }
    let (child, _reader) = start_restore();
    r.put("part-39", "another editor");
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("file changed during restore"));
    assert_eq!(r.get("part-39"), b"another editor");
}
