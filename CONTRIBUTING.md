# Contributing to Be4fter

Start with a reproducible CLI session in a disposable project. Include the operating system, Git version, Be4fter version and the behavior you expected. Use the private reporting route in [SECURITY.md](SECURITY.md) for security findings.

Build with Rust 1.89 or newer. Git and Node 18 or newer are needed for the full integration and packaging checks.

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
npm run build
npm run test:package
```

When a change affects recovery, test in a temporary Git repository and check the working files, index and current branch. Include a regression test for the behavior you changed.

This repository tracks release work in `.be4fter/`. Run `be4fter init` in a fresh checkout, inspect `be4fter plan` and review the commands before granting local approval. Use `be4fter context` to find the current task. Keep machine-specific evidence in the ignored local directory.

### Publish a version

From the reviewed release commit on `main`, run:

```sh
python scripts/publish.py
```

The script reads the version from the manifests and uses the existing six-platform CI build for npm, crates.io, and GitHub Packages. It waits for CI if needed. It verifies archive digests, skips matching versions on retry, and stops on a conflicting published checksum. Run `python scripts/publish.py --check` to inspect the artifacts and publication state without uploading.

Use Python 3.11+, Git, npm and Cargo. Sign in with `npm login` and `cargo login` (or set `CARGO_REGISTRY_TOKEN`). The script uses your Git HTTPS credential for github.com or `GH_TOKEN` with repository Actions read/write and contents read. GitHub Actions publishes the scoped package with its own token. Complete npm's browser prompt if it requests two-factor authentication.

Open a pull request describing the user-visible change and the checks you ran. CI runs on six native platforms and packages their binaries into one npm archive.
