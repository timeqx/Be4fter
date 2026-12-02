"""Publish Be4fter's verified main build to npm, crates.io and GitHub Packages."""
import argparse
import base64
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen
import zipfile

ROOT = Path(__file__).resolve().parents[1]
API = "https://api.github.com/repos/timeqx/Be4fter"
WORKFLOW = "/actions/workflows/build.yml"
NPM = "https://registry.npmjs.org"
CRATES = "https://crates.io/api/v1/crates"
USER_AGENT = "Be4fter release (github.com/timeqx/Be4fter)"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def request(url, *, data=None, token=None, content_type="application/json", method=None):
    req = Request(url, data=data, method=method, headers={"User-Agent": USER_AGENT})
    if token:
        # urllib omits unredirected headers when following the artifact download redirect.
        req.add_unredirected_header("Authorization", token)
    if data is not None:
        req.add_header("Content-Type", content_type)
    with urlopen(req, timeout=60) as response:
        return response.read()


def github_token():
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if not token:
        result = subprocess.run(
            ["git", "credential", "fill"], input="protocol=https\nhost=github.com\n\n",
            capture_output=True, text=True,
            env={**os.environ, "GIT_TERMINAL_PROMPT": "0", "GCM_INTERACTIVE": "Never"},
        )
        token = dict(line.split("=", 1) for line in result.stdout.splitlines() if "=" in line).get("password")
    require(token, "Sign in to Git for github.com or set GH_TOKEN with Actions access.")
    return "Bearer " + token


def registry(url):
    try:
        return json.loads(request(url))
    except HTTPError as err:
        if err.code == 404:
            return None
        raise


def wait_for(probe, description, timeout=900):
    deadline = time.monotonic() + timeout
    while True:
        result = probe()
        if result:
            return result
        require(time.monotonic() < deadline, f"Timed out waiting for {description}. Rerun this command to resume.")
        time.sleep(5)


def artifact(entry, filename, token):
    require(not entry["expired"], "CI artifact expired: " + filename)
    archive = request(API + f"/actions/artifacts/{entry['id']}/zip", token=token)
    require(entry["digest"] == "sha256:" + hashlib.sha256(archive).hexdigest(), "CI digest mismatch: " + filename)
    with zipfile.ZipFile(io.BytesIO(archive)) as z:
        require(z.namelist() == [filename], "Unexpected CI artifact contents: " + filename)
        return z.read(filename)


def cargo_upload(crate, package, version, sha):
    # Use Cargo's metadata and the CI-built archive so the published checksum matches Linux CI on every host.
    with tarfile.open(fileobj=io.BytesIO(crate), mode="r:gz") as tar:
        prefix = f"be4fter-{version}/"
        require(json.load(tar.extractfile(prefix + ".cargo_vcs_info.json"))["git"]["sha1"] == sha, "Crate commit mismatch")
        readme = tar.extractfile(prefix + package["readme"]).read().decode("utf-8")
    fields = ("features", "authors", "description", "documentation", "homepage", "keywords",
              "categories", "license", "license_file", "repository", "links", "rust_version")
    meta = {field: package[field] for field in fields}
    meta.update(name="be4fter", vers=version, deps=[], readme=readme, readme_file=package["readme"], badges={})
    for dep in package["dependencies"]:
        require(dep["source"] == "registry+https://github.com/rust-lang/crates.io-index" and not dep["registry"],
                "Be4fter release dependencies must come from crates.io")
        meta["deps"].append(dict(name=dep["name"], version_req=dep["req"], kind=dep["kind"] or "normal",
                                 features=dep["features"], optional=dep["optional"], target=dep["target"],
                                 default_features=dep["uses_default_features"], explicit_name_in_toml=dep["rename"], registry=None))
    meta = json.dumps(meta).encode()
    return struct.pack("<I", len(meta)) + meta + struct.pack("<I", len(crate)) + crate


def cargo_token():
    token = os.environ.get("CARGO_REGISTRY_TOKEN")
    if not token:
        path = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "credentials.toml"
        if path.is_file():
            token = tomllib.loads(path.read_text("utf-8")).get("registry", {}).get("token")
    require(token, "Use cargo login or provide CARGO_REGISTRY_TOKEN with publish access for be4fter.")
    return token


def check_digest(actual, expected, name):
    if actual is None:
        return False
    require(actual == expected, f"{name} already exists with different bytes. Refusing to replace it.")
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify CI archives and public registry state without publishing")
    args = parser.parse_args()
    os.chdir(ROOT)
    version = json.loads(Path("package.json").read_bytes())["version"]
    require(re.fullmatch(r"\d+\.\d+\.\d+", version), "Expected a stable Be4fter release version")
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    subprocess.run(["git", "diff", "--exit-code", "--quiet", "HEAD", "--", "Cargo.toml", "Cargo.lock", "package.json"], check=True)
    token = github_token()

    def api(path):
        return json.loads(request(API + path, token=token))

    def check_main():
        require(api("/commits/main")["sha"] == sha, "Check out the intended merged main commit before publishing.")

    check_main()
    def runs(event):
        return api(f"{WORKFLOW}/runs?branch=main&event={event}&head_sha={sha}&per_page=100")["workflow_runs"]

    def verified_build():
        matches = runs("push")
        if not matches:
            return None
        run = matches[0]
        if run["status"] != "completed":
            return None
        require(run["conclusion"] == "success", "Main CI did not pass: " + run["html_url"])
        return run

    print(f"Checking be4fter {version} at {sha[:12]} on main", flush=True)
    build = wait_for(verified_build, "merged-main CI")
    run_id = build["id"]
    jobs = api(f"/actions/runs/{run_id}/jobs?per_page=100")["jobs"]
    required = [j for j in jobs if j["name"].startswith("native (") or j["name"] == "package"]
    require(len(required) == 7 and all(j["conclusion"] == "success" for j in required), "Expected six passing native jobs and archive verification")
    items = {a["name"]: a for a in api(f"/actions/runs/{run_id}/artifacts")["artifacts"]}
    require("be4fter-github-packages" in items and not items["be4fter-github-packages"]["expired"], "Scoped CI archive unavailable")
    filename = f"be4fter-{version}.tgz"
    npm_bytes = artifact(items["be4fter-npm"], filename, token)
    crate = artifact(items["be4fter-crate"], f"be4fter-{version}.crate", token)
    cargo = json.loads(subprocess.check_output(["cargo", "metadata", "--no-deps", "--locked", "--offline", "--format-version", "1"]))
    package = next(p for p in cargo["packages"] if p["name"] == "be4fter")
    require(package["version"] == version, "Cargo and npm versions differ")
    payload = cargo_upload(crate, package, version, sha)
    integrity = "sha512-" + base64.b64encode(hashlib.sha512(npm_bytes).digest()).decode()
    checksum = hashlib.sha256(crate).hexdigest()

    def npm_verified():
        entry = registry(f"{NPM}/be4fter/{version}")
        return check_digest(entry["dist"]["integrity"] if entry else None, integrity, "npm")

    def crate_verified():
        entry = registry(f"{CRATES}/be4fter/{version}")
        if entry:
            require(not entry["version"]["yanked"], "This crate version is yanked")
        return check_digest(entry["version"]["checksum"] if entry else None, checksum, "crates.io")

    title = f"Publish {version} from run {run_id}"
    def publication():
        return next((r for r in runs("workflow_dispatch") if r["display_title"] == title), None)

    npm_done, cargo_done, scoped = npm_verified(), crate_verified(), publication()
    scoped_status = (scoped["conclusion"] or scoped["status"]) if scoped else "pending"
    print(f"Verified CI artifacts from {build['html_url']}", flush=True)
    print(f"npm: {'verified' if npm_done else 'pending'} | crates.io: {'verified' if cargo_done else 'pending'} | GitHub Packages: {scoped_status}", flush=True)
    if args.check:
        return
    npm = shutil.which("npm.cmd" if os.name == "nt" else "npm")
    if not npm_done:
        latest = registry(f"{NPM}/be4fter/latest")
        if latest:
            before = latest["version"]
            require(re.fullmatch(r"\d+\.\d+\.\d+", before) and
                    tuple(map(int, before.split("."))) <= tuple(map(int, version.split("."))),
                    f"Refusing to move npm latest back from {before} to {version}")
        require(npm, "Install npm and sign in using npm login")
        subprocess.run([npm, "whoami", "--registry=" + NPM], check=True)
    credential = None if cargo_done else cargo_token()
    check_main()
    if not scoped or (scoped["status"] == "completed" and scoped["conclusion"] != "success"):
        previous = scoped["id"] if scoped else None
        inputs = {"github_packages_version": version, "verified_run_id": str(run_id)}
        request(API + WORKFLOW + "/dispatches", data=json.dumps({"ref": "main", "inputs": inputs}).encode(), token=token)
        def dispatched():
            new = publication()
            return new if new and new["id"] != previous else None
        scoped = wait_for(dispatched, "GitHub Packages dispatch", 120)
    print("GitHub Packages: " + scoped["html_url"], flush=True)
    if not cargo_done:
        result = json.loads(request(CRATES + "/new", data=payload, token=credential, method="PUT", content_type="application/octet-stream"))
        require(not result.get("errors"), str(result.get("errors")))
    if not npm_done:
        with tempfile.TemporaryDirectory(prefix="be4fter-publish-") as temp:
            archive = Path(temp) / filename
            archive.write_bytes(npm_bytes)
            subprocess.run([npm, "publish", str(archive), "--registry=" + NPM, "--tag=latest", "--access=public", "--auth-type=web"], check=True)
    wait_for(crate_verified, "crates.io checksum")
    wait_for(npm_verified, "public npm integrity")
    if not npm_done:
        wait_for(lambda: (registry(f"{NPM}/be4fter/latest") or {}).get("version") == version, "npm latest tag")
    def scoped_verified():
        run = api(f"/actions/runs/{scoped['id']}")
        if run["status"] != "completed":
            return False
        require(run["conclusion"] == "success", "GitHub Packages publication failed: " + run["html_url"])
        jobs = api(f"/actions/runs/{scoped['id']}/jobs")["jobs"]
        require(any(j["name"] == "publish-github" and j["conclusion"] == "success" for j in jobs), "GitHub Packages publish job did not succeed")
        return True
    wait_for(scoped_verified, "GitHub Packages integrity")
    print(f"Verified be4fter@{version} on npm, crates.io and GitHub Packages.")


if __name__ == "__main__":
    try:
        main()
    except HTTPError as err:
        sys.exit(f"HTTP {err.code}: {err.read(600).decode(errors='replace')}")
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError, URLError) as err:
        sys.exit(str(err))
