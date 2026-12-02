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

For a published npm release, download the verified `be4fter-npm` artifact from the successful workflow on the intended merged commit. Publish its `be4fter-<version>.tgz` by path. A checkout built on one machine contains only that machine's executable.

Open a pull request describing the user-visible change and the checks you ran. CI runs on six native platforms and packages their binaries into one npm archive.
