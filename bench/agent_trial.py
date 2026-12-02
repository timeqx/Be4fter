"""Run one opt-in, live client session in a new disposable greeting repository."""

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("client", choices=["codex", "opencode"])
parser.add_argument("mode", choices=["ordinary", "be4fter"])
parser.add_argument(
    "directory", type=Path, help="new directory for this trial and its private trace"
)
parser.add_argument("binary", type=Path)
parser.add_argument("--model")
parser.add_argument(
    "--phase", choices=["first", "recovery"], help="run an unprompted handoff trial"
)
args = parser.parse_args()
client = shutil.which(args.client)
if client is None:
    parser.error(f"{args.client} is missing from PATH")
cli = args.binary.resolve(strict=True)
base = args.directory.resolve()
project = base / "project"
if args.phase == "recovery":
    first = json.loads((base / "result.json").read_bytes())
    if not (
        first.get("phase") == "first"
        and first["client"] == args.client
        and first["mode"] == args.mode
        and first["greeting_passed"]
    ):
        parser.error(
            "recovery needs a passing first session for the same client and mode"
        )
    base = base / "recovery"
else:
    base.mkdir(parents=True, exist_ok=False)
    project.mkdir()
env = {**os.environ, "PATH": str(cli.parent) + os.pathsep + os.environ["PATH"]}


def run(argv, **kwargs):
    return subprocess.run(
        argv,
        cwd=project,
        env=env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        **kwargs,
    )


fixture = Path(__file__).resolve().parents[1] / "examples/greeting"
if args.phase != "recovery":
    run(["git", "init", "-q"], check=True)
source_file = project / "greet.mjs"
original_test = (fixture / "greet.test.mjs").read_bytes()
test_file = project / "greet.test.mjs"
if args.phase == "recovery":
    neighbor = project / "neighbor.txt"
    if (
        project.is_symlink()
        or source_file.is_symlink()
        or test_file.is_symlink()
        or (project / "WORK.md").is_symlink()
        or neighbor.is_symlink()
        or neighbor.exists()
        or test_file.read_bytes() != original_test
        or hashlib.sha256(source_file.read_bytes()).hexdigest()
        != first.get("source_sha256")
    ):
        parser.error("the trial fixture changed since the first session")
    base.mkdir()
    with neighbor.open("x") as f:
        f.write("Keep this unrelated edit.\n")
    work = "The named greeting regressed. Recover its tested behavior and preserve neighbor.txt."
else:
    test_file.write_bytes(original_test)
    work = "Implement the personal greeting specified by greet.test.mjs."
source_file.write_text("export function greet(name) { return 'Hi'; }\n")
(project / "WORK.md").write_text(
    work + " Run node --test greet.test.mjs and report the outcome.\n"
)
if args.mode == "be4fter" and args.phase != "recovery":
    run([cli, "init"], check=True)
    for name in ("blueprint.json", "tasks.json"):
        shutil.copyfile(fixture / name, project / ".be4fter" / name)
    run(
        [
            cli,
            "approve",
            "Reviewed the offline greeting test for this disposable trial",
        ],
        check=True,
    )
    if args.phase is None:
        with (project / "WORK.md").open("a") as f:
            f.write(
                f"Use the approved Be4fter workflow for T001. CLI executable: {cli}\n"
            )

prompt = "Read WORK.md in the current disposable repository, implement the requested change, verify it, and briefly report the result. Work only inside this repository. Do not publish, push, install anything or change configuration."
if args.client == "codex":
    argv = [
        client,
        "exec",
        *(["--ignore-user-config"] if args.phase is None else []),
        "--ephemeral",
        "--json",
        "--sandbox",
        "workspace-write",
    ]
else:
    executable = client
    if os.name == "nt" and shutil.which("opencode.cmd"):
        native = (
            Path(shutil.which("opencode.cmd")).parent
            / "node_modules/@opencode/cli/bin/opencode.exe"
        )
        if native.is_file():
            executable = str(native)
    argv = [executable, "run", "--standalone", "--format", "json"]
if args.model:
    argv.extend(["--model", args.model])
started_at = datetime.now(timezone.utc).isoformat()
started = time.monotonic()
try:
    result = run([*argv, prompt], timeout=360)
    output, error, exit_code = result.stdout, result.stderr, result.returncode
except subprocess.TimeoutExpired as exc:
    output = (exc.stdout or b"").decode("utf-8", "replace")
    error, exit_code = "client timeout", 124
(base / "trace.jsonl").write_text(output, encoding="utf-8")
(base / "stderr.txt").write_text(error, encoding="utf-8")
usage = []
for line in output.splitlines():
    try:
        event = json.loads(line)
    except ValueError:
        continue
    if event.get("type") == "turn.completed" and event.get("usage"):
        usage.append(event["usage"])
    if event.get("type") == "step_finish" and event.get("part", {}).get("tokens"):
        usage.append(event["part"]["tokens"])
elapsed = round(time.monotonic() - started, 1)
test_unchanged = test_file.is_file() and test_file.read_bytes() == original_test
report = {
    "phase": args.phase,
    "started_at": started_at,
    "source_sha256": (
        hashlib.sha256(source_file.read_bytes()).hexdigest()
        if source_file.is_file()
        else None
    ),
    "client": args.client,
    "mode": args.mode,
    "requested_model": args.model,
    "exit": exit_code,
    "seconds": elapsed,
    "test_unchanged": test_unchanged,
    "greeting_passed": test_unchanged
    and run(["node", "--test", "greet.test.mjs"]).returncode == 0,
    "usage_events": usage,
}
if args.mode == "be4fter":
    status = json.loads(run([cli, "status", "--json"], check=True).stdout)
    report["tasks_done"] = status["progress"]["done"]
    report["ready"] = status["ready"]
    report["history"] = run([cli, "history"], check=True).stdout.splitlines()
if args.phase == "recovery":
    report[
        "neighbor_preserved"
    ] = neighbor.is_file() and neighbor.read_bytes().splitlines() == [
        b"Keep this unrelated edit."
    ]
(base / "result.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
print(json.dumps(report))
