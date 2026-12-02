# <img src="docs/mark.svg" width="38" height="38" alt=""> Be4fter

[![Published npm version](https://img.shields.io/npm/v/be4fter?color=32735c)](https://www.npmjs.com/package/be4fter) [![Published crates.io version](https://img.shields.io/crates/v/be4fter?color=32735c)](https://crates.io/crates/be4fter) [![Build and test status on main](https://github.com/timeqx/Be4fter/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/timeqx/Be4fter/actions/workflows/build.yml?query=branch%3Amain) [![MIT license](https://img.shields.io/badge/license-MIT-4a7162)](LICENSE)

**Local project memory for AI coding agents.** Run `be4fter context` when a new session starts. It shows the approved goal, the current task and the criterion that task must meet. Later, if a code change invalidates a passing check, Be4fter flags the evidence as stale.

Be4fter runs on your machine. It makes zero model calls and needs no server. Codex, OpenCode, Cursor and GitHub Copilot's coding agent can use the shared project instructions. Claude Code and Gemini CLI have dedicated setup options. [Setup and tested clients](docs/agent-compatibility.md)

## Install

| Install with | Command |
| --- | --- |
| npm (Node.js 18+) | `npm install -g be4fter@latest` |
| Cargo (Rust 1.89+) | `cargo install be4fter --locked` |
| GitHub Packages (authenticated npm) | `npm install -g @timeqx/be4fter@latest --registry=https://npm.pkg.github.com` |

Run the same command again to update. For GitHub Packages, sign in to its registry with a GitHub personal access token (classic) that has `read:packages`. [GitHub Packages authentication](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-npm-registry#authenticating-to-github-packages)

Run `be4fter --version` to check the installation. For a one-time setup with npm, run `npx be4fter init`. Standalone executables are available for Windows, macOS and Linux (glibc), on x64 and ARM64. Git enables checkpoints and recovery. [Download binaries and checksums](https://github.com/timeqx/Be4fter/releases/latest)

## See a passing check go stale

In this 14-second recording, a greeting passes its test. An edit leaves the task **100% complete** but drops verified requirements to **0/1**. The developer previews a restore and recovers the tested file.

![Terminal recording of the greeting test passing, its evidence becoming stale after an edit, and a checkpoint restoring the verified file.](https://raw.githubusercontent.com/timeqx/Be4fter/main/docs/demo.gif)

## Start a project

Run these commands in the project you want to track. Replace the example goal with one of your own.

```sh
be4fter init --goal "Greet the reader by name"
be4fter plan
```

This creates a draft requirement and a linked task, installs the project skill and preserves existing `AGENTS.md` instructions. Inspect the criterion and any check commands before approving them. The greeting fixture includes a runnable Node test and the blueprint that maps it to the requirement. [Try the worked example](docs/cli.md#run-the-greeting-example)

With v0.1.1 or newer, run `be4fter init --agent claude` to enable Claude Code's `/be4fter` skill, or `be4fter init --agent gemini` for Gemini CLI. You can repeat `--agent` to enable both in the same project.

| When you want to… | Run |
| --- | --- |
| Resume in a new agent session | `be4fter context` |
| Start work with a Git recovery point | `be4fter before T001` |
| Finish the task and run its automated checks | `be4fter after T001` |
| See what changed since a checkpoint | `be4fter diff cp-001` |
| Preview recovery before touching working files | `be4fter restore cp-001 --preview` |
| Rerun approved checks and see release readiness | `be4fter check` |

On the greeting fixture, `context` produced **64 tokens** and `status` produced **51**, measured with `o200k_base`. These counts cover the command output for that example. [Reproduce the benchmark](docs/cli.md#tests-packaging-and-token-budget)

## Project links

[Repository benchmarks and live agent results](docs/reliability.md) · [CLI reference](docs/cli.md) · [Be4fter’s own release blueprint](.be4fter/blueprint.json) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Share image](docs/social-preview.png)

