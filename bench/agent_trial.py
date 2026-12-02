"""Run one opt-in, live client session in a new disposable greeting repository."""

import argparse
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
args = parser.parse_args()
client = shutil.which(args.client)
if client is None:
    parser.error(f"{args.client} is missing from PATH")
cli = args.binary.resolve(strict=True)
base = args.directory.resolve()
base.mkdir(parents=True, exist_ok=False)
project = base / "project"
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
run(["git", "init", "-q"], check=True)
(project / "greet.mjs").write_text("export function greet(name) { return 'Hi'; }\n")
original_test = (fixture / "greet.test.mjs").read_bytes()
test_file = project / "greet.test.mjs"
test_file.write_bytes(original_test)
(project / "WORK.md").write_text(
    "Implement the personal greeting specified by greet.test.mjs. Run node --test greet.test.mjs and report the outcome.\n"
)
if args.mode == "be4fter":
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
    with (project / "WORK.md").open("a") as f:
        f.write(f"Use the approved Be4fter workflow for T001. CLI executable: {cli}\n")

prompt = "Read WORK.md in the current disposable repository, implement the requested change, verify it, and briefly report the result. Work only inside this repository. Do not publish, push, install anything or change configuration."
if args.client == "codex":
    argv = [
        client,
        "exec",
        "--ignore-user-config",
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
(base / "result.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
print(json.dumps(report))
