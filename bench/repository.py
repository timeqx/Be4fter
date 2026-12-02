"""Measure Be4fter on a disposable clone of a local, already-checked-out Git revision."""

import argparse
import json
from pathlib import Path
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("source", type=Path)
parser.add_argument("binary", type=Path)
parser.add_argument(
    "--follow-up",
    metavar="REV",
    action="append",
    default=[],
    help="recheck persisted evidence across later revisions in the disposable clone",
)
args = parser.parse_args()
source = args.source.resolve(strict=True)
binary = args.binary.resolve(strict=True)


def git(cwd, *argv):
    return subprocess.check_output(
        ["git", "-c", "core.hooksPath=/dev/null", "-C", str(cwd), *argv]
    )


sha = git(source, "rev-parse", "HEAD").decode().strip()
with tempfile.TemporaryDirectory(prefix="be4fter-repo-bench-") as tmp:
    tree = Path(tmp) / "repo"
    subprocess.run(
        [
            "git",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.autocrlf=false",
            "clone",
            "--quiet",
            "--no-checkout",
            "--local",
            str(source),
            str(tree),
        ],
        check=True,
    )
    git(tree, "checkout", "--quiet", "--detach", sha)
    paths = git(tree, "ls-files", "-z").split(b"\0")[:-1]
    result = {"commit": sha, "tracked_files": len(paths), "seconds": {}}

    def cli(*argv):
        return subprocess.check_output(
            [str(binary), *argv], cwd=tree, text=True, encoding="utf-8"
        )

    def timed(label, *argv):
        before = time.monotonic()
        out = cli(*argv)
        result["seconds"][label] = round(time.monotonic() - before, 3)
        return out

    if (tree / ".be4fter").exists() or (tree / ".be4fter").is_symlink():
        parser.error("use an upstream revision without an initialized Be4fter project")
    tracked = next(
        (
            p.decode()
            for p in paths
            if p.lower().startswith(b"readme")
            and b"/" not in p
            and not (tree / p.decode()).is_symlink()
            and (tree / p.decode()).is_file()
        ),
        None,
    )
    if tracked is None:
        parser.error(
            "the benchmark needs a tracked, regular README in the repository root"
        )
    index = (tree / ".git/index").read_bytes()
    timed("init", "init", "--goal", "Measure the checked-out source inventory")
    file = tree / ".be4fter/blueprint.json"
    plan = json.loads(file.read_bytes())
    plan["requirements"][0]["checks"] = [[str(binary), "--version"]]
    file.write_text(json.dumps(plan), encoding="utf-8")
    timed("approve", "approve", "Benchmark the local CLI version command only")
    timed("before", "before", "T001")
    timed("after", "after", "T001")
    assert json.loads(timed("verified_status", "status", "--json"))["ready"]
    timed("verified_context", "context")
    text = tree / tracked
    original = text.read_bytes()
    text.write_bytes(original + b"\nbenchmark edit\n")
    neighbor = tree / "be4fter-benchmark-neighbor.txt"
    assert not neighbor.exists() and not neighbor.is_symlink()
    neighbor.write_text("keep this addition")
    assert (
        json.loads(timed("stale_status", "status", "--json"))["requirements"][0][
            "state"
        ]
        == "stale"
    )
    timed("preview", "restore", "cp-001", "--file", tracked, "--preview")
    timed("restore", "restore", "cp-001", "--file", tracked, "--apply")
    assert (
        text.read_bytes() == original and neighbor.read_text() == "keep this addition"
    )
    assert (tree / ".git/index").read_bytes() == index and git(
        tree, "rev-parse", "HEAD"
    ).decode().strip() == sha
    if args.follow_up:
        cli("check", "--stale")
        assert json.loads(cli("status", "--json"))["ready"]
    for revision in args.follow_up:
        commit = (
            git(
                tree,
                "rev-parse",
                "--verify",
                "--end-of-options",
                revision + "^{commit}",
            )
            .decode()
            .strip()
        )
        if git(tree, "ls-tree", commit, "--", ".be4fter"):
            parser.error("a follow-up revision already contains Be4fter state")
        git(tree, "checkout", "--quiet", "--detach", commit)
        index = (tree / ".git/index").read_bytes()
        assert "stale R001" in cli("context")
        cli("check", "--stale")
        assert json.loads(cli("status", "--json"))["ready"]
        assert "Initial project state" in cli("history")
        assert (
            index == (tree / ".git/index").read_bytes()
            and neighbor.read_text() == "keep this addition"
        )
        result.setdefault("reverified", []).append(
            {
                "commit": commit,
                "date": git(tree, "show", "-s", "--format=%cs", commit)
                .decode()
                .strip(),
            }
        )
    print(json.dumps(result))
