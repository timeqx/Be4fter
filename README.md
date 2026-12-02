# Be4fter

**Give your next coding session a place to start.** Be4fter is a local CLI for coding agents. It keeps the approved goal, the task in progress, and the evidence that each requirement works. When you switch agents or return a week later, run `be4fter context` to pick up the thread.

[![npm version](https://img.shields.io/npm/v/be4fter?color=32735c)](https://www.npmjs.com/package/be4fter) [![crates.io version](https://img.shields.io/crates/v/be4fter?color=32735c)](https://crates.io/crates/be4fter) [![Build and test status](https://github.com/timeqx/Be4fter/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/timeqx/Be4fter/actions/workflows/build.yml?query=branch%3Amain) [![MIT license](https://img.shields.io/badge/license-MIT-4a7162)](https://github.com/timeqx/Be4fter/blob/main/LICENSE)

## Watch a finished task lose its passing check

A greeting test passes. Then someone edits the source. The task stays **100% complete**, but verified requirements drop to **0/1**. In 14 seconds, the recording shows how to spot the stale result, preview a recovery, and get back to the tested file.

![Terminal demo of the greeting passing, its verification going stale after an edit, and the tested file being recovered.](https://raw.githubusercontent.com/timeqx/Be4fter/main/docs/demo.gif)

## Install v0.4.0

| Install with | Command |
| --- | --- |
| npm · Node.js 18+ | `npm install -g be4fter@0.4.0` |
| Cargo · Rust 1.89+ | `cargo install be4fter --version 0.4.0 --locked` |
| GitHub Packages · authenticated npm | `npm install -g @timeqx/be4fter@0.4.0 --registry=https://npm.pkg.github.com` |

Run `be4fter --version` to confirm. Standalone downloads cover Windows, macOS, and Linux (glibc) on x64 and ARM64. Be4fter makes no model calls and runs without a server. Git enables checkpoints and recovery. [Binaries and checksums](https://github.com/timeqx/Be4fter/releases/tag/v0.4.0) · [GitHub Packages sign-in](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-npm-registry#authenticating-to-github-packages)

## Try it in your project

From your Git repository, give the first task an observable outcome.

```sh
be4fter init --goal "Greet the reader by name"
be4fter plan
```

Be4fter creates requirement `R001` and task `T001`. Set the criterion and its test command in `.be4fter/blueprint.json`, then read the plan again. Once you have reviewed the check, start the task.

```sh
be4fter approve "Reviewed the greeting criterion and test command"
be4fter before T001
```

Make the change, then run `be4fter after T001` to checkpoint the result and run its configured check. A requirement without an automated check needs a recorded human review. For a copyable blueprint and a working Node test, follow the [greeting walkthrough](https://github.com/timeqx/Be4fter/blob/main/docs/cli.md#run-the-greeting-example).

When you open a new coding session, try asking your agent:

> Run `be4fter context`. Tell me which task is next, what must pass, and whether the last result is still current.

Claude Code and Gemini CLI have dedicated setup commands. Run `be4fter init --agent claude` or `be4fter init --agent gemini` in an existing project. Codex, OpenCode, Cursor, and GitHub Copilot can use the shared project instructions. [Client setup and observed support](https://github.com/timeqx/Be4fter/blob/main/docs/agent-compatibility.md)

## What you can do in v0.4

| When | Command | What you get |
| --- | --- | --- |
| Hand a task to another session | `be4fter remember T001 "Greeting lives in greet.mjs"` | A task-specific note the next session can read with `be4fter context T001`. |
| A later edit changes tested inputs | `be4fter check --stale` | Fresh results for the affected requirements. Manual criteria identify where a reviewer is needed. |
| One file needs to go back | `be4fter restore cp-001 --file greet.mjs --preview` | A preview for that file. Applying the selection preserves neighboring edits and the Git index. |
| Review a release | `be4fter audit` | Each criterion alongside its checks and evidence, including gaps that still need review. |
| Start the next milestone | `be4fter milestone archive` | The completed plan and its evidence stay available. Then `be4fter milestone start v0.5` opens a fresh draft. |

**Tested on Git and ripgrep.** On Git’s 4,575 tracked files, a verified context read took **0.68 seconds** and completing a task with whole-project verification took **37.11 seconds** in one Windows x64 run. Both repositories detected an edit and restored the original file while preserving the Git index. In a separate greeting trial, OpenCode completed the full workflow and used more tokens than its ordinary session. [Measurements, commands, and limits](https://github.com/timeqx/Be4fter/blob/main/docs/reliability.md)

v0.4 also tests upgrades from v0.1-format projects and protects edits made during an interrupted milestone change. [Changelog](https://github.com/timeqx/Be4fter/blob/main/CHANGELOG.md) · [CLI reference](https://github.com/timeqx/Be4fter/blob/main/docs/cli.md)

## Share a real workflow

Tried Be4fter with another agent or a larger repo? Open an issue with the client, OS, Be4fter version, and the commands that reproduced your result. That gives others a workflow they can verify. [Report an issue](https://github.com/timeqx/Be4fter/issues/new/choose) · [Contribute](https://github.com/timeqx/Be4fter/blob/main/CONTRIBUTING.md) · [Security](https://github.com/timeqx/Be4fter/blob/main/SECURITY.md)

