use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::{TempDir, tempdir};

struct Repo(TempDir);
impl Repo {
    fn new(git: bool) -> Self {
        let repo = Self(tempdir().unwrap());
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
    fn cmd(&self, name: &str, args: &[&str]) -> Output {
        Command::new(name)
            .args(args)
            .current_dir(self.path())
            .env("GIT_CONFIG_GLOBAL", self.file(".missing-gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .unwrap()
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
