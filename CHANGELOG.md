# Changelog

## 0.4.1 (unreleased)

- Added a two-command quick workflow and bounded large handoffs with a full-context option.
- Reused unchanged checkpoint objects and made read-only handoffs work with protected Git metadata.
- Added opt-in local reapproval when sensitive check scripts change.
- Measured fresh Codex handoffs and regression recovery with neutral prompts. [Results and limits](docs/reliability.md)

## 0.4.0

- Added reproducible repository benchmarks and ordinary-versus-Be4fter agent trials. [Measurements and limitations](docs/reliability.md)
- Tested upgrades from v0.1 and interrupted milestone rollover. Retrying a rollover now detects edits made after interruption and preserves them for recovery.
- Updated the incomplete npm staging error to identify the verified six-platform archive.

## 0.3.0

- Added milestone archives, on-demand requirement audits, structured and compact output, bounded verification, and project maintenance commands.

## 0.2.0

- Added task dependencies, blocked and reopened work, task memories, selective restore, and targeted verification.

## 0.1.1

- Added opt-in Claude Code and Gemini CLI setup to new and existing Be4fter projects with `init --agent claude` and `init --agent gemini`.
- Added a GitHub Packages distribution under `@timeqx/be4fter` with the same six native binaries as the public npm package.

## 0.1.0

- Introduced a local Rust CLI and an npm launcher for Windows, macOS and Linux on x64 and ARM64.
- Added persistent blueprints, approval history, linked tasks, compact agent context and human-friendly requirement and task creation.
- Added Git checkpoints, diffs, restore previews and a pre-restore recovery point.
- Added checkout-local approval for automated checks and fingerprints for detecting stale verification evidence.
- Added a project skill, an executable greeting example and a reproducible context benchmark.
