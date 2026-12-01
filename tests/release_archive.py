"""Check a packed release against its tested native artifacts and package allowlist."""
import argparse
import hashlib
import json
from pathlib import Path
import tarfile

TARGETS = {
    "win32-x64": 0x8664, "win32-arm64": 0xAA64,
    "linux-x64": 62, "linux-arm64": 183,
    "darwin-x64": 0x01000007, "darwin-arm64": 0x0100000C,
}
ASSETS = [
    "LICENSE", "README.md", "package.json", "npm/bin/be4fter.js", "npm/stage.mjs",
    "examples/greeting/blueprint.json", "examples/greeting/tasks.json",
    "examples/greeting/greet.mjs", "examples/greeting/greet.test.mjs",
]

def require(ok, message):
    if not ok:
        raise ValueError(message)

def check_cpu(target, data):
    if target.startswith("win32"):
        pe = int.from_bytes(data[60:64], "little")
        require(data[:2] == b"MZ" and data[pe:pe+4] == b"PE\0\0", target)
        cpu = int.from_bytes(data[pe+4:pe+6], "little")
    elif target.startswith("linux"):
        require(data[:6] == b"\x7fELF\x02\x01", target)
        cpu = int.from_bytes(data[18:20], "little")
    else:
        require(data[:4] == b"\xcf\xfa\xed\xfe", target)
        cpu = int.from_bytes(data[4:8], "little")
    require(cpu == TARGETS[target], f"wrong architecture for {target}")

def verify(archive, native_dir, github_packages=False):
    root = Path(__file__).resolve().parents[1]
    manifest = json.loads((root / "package.json").read_bytes())
    require(manifest["name"] == "be4fter", "unexpected public package name")
    if github_packages:
        manifest["name"] = "@timeqx/be4fter"
        manifest["publishConfig"] = {**manifest.get("publishConfig", {}), "registry": "https://npm.pkg.github.com"}
    filename = manifest["name"].removeprefix("@").replace("/", "-")
    require(archive.name == f"{filename}-{manifest['version']}.tgz", "wrong release version or name")
    native = {
        f"npm/native/{t}/be4fter" + (".exe" if t.startswith("win32") else ""): t
        for t in TARGETS
    }
    with tarfile.open(archive, "r:gz") as tar:
        members = tar.getmembers()
        expected = {"package/" + name for name in [*ASSETS, *native]}
        require(len(members) == len(expected) and {m.name for m in members} == expected, "unexpected, duplicate or missing package entries")
        for m in members:
            require(m.isfile(), f"unexpected entry type for {m.name}")
            name = m.name.removeprefix("package/")
            data = tar.extractfile(m).read()
            if name in native:
                target = native[name]
                require(data == (native_dir / target / Path(name).name).read_bytes(), f"artifact mismatch: {target}")
                check_cpu(target, data)
                require(target.startswith("win32") or m.mode & 0o111, f"missing executable permission: {target}")
                print(target, hashlib.sha256(data).hexdigest())
            elif name == "package.json":
                require(json.loads(data) == manifest, "packed manifest differs from source")
            else:
                require(data == (root / name).read_bytes(), f"source mismatch: {name}")
    print(archive.name, hashlib.sha256(archive.read_bytes()).hexdigest())

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--native-dir", type=Path, default=Path("npm/native"))
    parser.add_argument("--github-packages", action="store_true")
    args = parser.parse_args()
    verify(args.archive, args.native_dir, args.github_packages)
