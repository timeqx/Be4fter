# Be4fter CLI reference

## Run the greeting example

In a fresh directory outside an existing project, run `git init` and `be4fter init`. Copy `greet.mjs` and `greet.test.mjs` into that directory and the example `blueprint.json` and `tasks.json` into its `.be4fter/` directory. The fixture's one requirement maps to `node --test greet.test.mjs`. [Greeting fixture](../examples/greeting)

```sh
be4fter plan
be4fter approve "Reviewed the greeting criterion and its Node test"
be4fter before T001
be4fter context
be4fter after T001
be4fter check
```

The report should show one completed task, one verified requirement and a ready release. Edit `greet.mjs` and run `be4fter report` to see the stale result. Use `be4fter history` to find the checkpoint named `After T001`. Preview the restore before applying it.

For your own projects, `init --goal "…"` seeds a single task and requirement. Add criteria with `requirement add "…"` and link work with `task add "…" --requirement R002`. You can omit the ID when there is one requirement. Set `checks` and `inputs` in `.be4fter/blueprint.json` to capture automated evidence.

## Build from source

From a checkout with Rust 1.89 or newer, run `cargo install --path . --locked` to install the CLI, or `cargo build --release --locked` for a standalone executable in `target/release/`. To build an npm tarball for the current platform, run `npm run build` followed by `npm pack`. Packaged binaries run without a Rust toolchain.

## Task handoffs and recovery (v0.2)

Use `task depend T002 T001` to make T001 a prerequisite and `task undepend T002 T001` to remove it. Only completed prerequisites unlock work. Use `task block|skip|cancel TASK REASON` and `task reopen TASK` to record changes. Skipped and cancelled tasks leave the progress denominator. Their requirements still need passing evidence. When several active tasks share a requirement, the last one to finish runs its checks.

Use `remember T001 "Last action, relevant file or unresolved issue"` for a task-specific handoff and `decide "Architectural choice"` for a project decision. `context [TASK]` shows recent relevant notes, blockers and verification coverage. `check --requirement R001` checks one criterion and `check --stale` revisits only stale evidence. Both return success based on the selected requirements. A stale manual review requires fresh human evidence.

Use `restore cp-001 --file src/file.rs --preview` for one file, or pass a directory. After reviewing the listed paths, repeat the same selection with `--apply`. Other working files and the Git index are preserved.

## Long-term projects (v0.3)

Run `milestone archive` after all requirements pass. The archive retains the blueprint, tasks, configuration and approvals in `.be4fter/milestones/`. Verification details and handoff notes stay under `.be4fter/local/milestones/`. Then run `milestone start v0.3.0` to open a fresh draft. If a transition is interrupted, repeat the same start command.

Use `audit` to inspect each criterion, configured checks and evidence with the agent skill. `status --json` emits schema version 1, task states, requirement results and release readiness. `history --limit 5`, `diff --stat` and `report --compact` reduce output for long sessions.

Set `check_timeout_secs` (default 300) and `check_output_bytes` (default 8192 per command, split between stdout and stderr) in `.be4fter/config.json`. Logs retain the tail. A timeout fails the check. Check execution warns when local files named by command arguments or the npm package manifest change after approval. Review indirect dependencies separately.

`doctor` checks the plan, local command approval and shared installation. `upgrade` refreshes a stock skill and preserves custom instructions. `uninstall` previews removal. With `--apply`, it detaches stock integrations and moves the project state into an ignored `.be4fter-retired/` backup. Legacy Claude/Gemini imports with unknown ownership stay in place. Git recovery refs remain available.

## Small fixes and large handoffs (v0.4.1)

In an approved single-task quick project, run `be4fter before` to checkpoint the starting state and read the task and criterion. After editing, run `be4fter after` to verify the task, save the checkpoint, and see readiness. This takes two CLI calls. Successful command output stays in `report`; a failure prints details and keeps the task in progress. Use explicit task IDs in larger projects.

Default context shows up to three blockers and three constraints, with an omission notice and a way to read the rest. A selected blocked task always shows its own reason. Use `be4fter context --full` or `be4fter context T002 --full` for full constraints, blockers and task-relevant notes. Read-only commands share existing checkout locks, including in workspaces that protect Git metadata. Checkpoints need write access to the Git worktree metadata.

To require renewed local approval when a verification script changes, set `"sensitive": true` on its requirement, then review the blueprint and run `be4fter approve "reason"`. Be4fter checks eligible project-relative files named by command arguments and `package.json` for npm commands. A changed, added, or removed monitored file blocks the sensitive command. Reapproving retains the existing blueprint revision and leaves changed evidence stale until a new check passes. The setting is optional and existing requirements continue to warn. Review dependencies loaded indirectly and tools outside the repository separately.

Checkpoints compare current raw Git blob IDs and file modes with the last retained checkpoint. A new point writes changed content and reuses existing objects. Be4fter reads file contents even when size and modification time are unchanged. [Benchmarks and session measurements](reliability.md)

## Everyday commands

| Command | Effect |
| --- | --- |
| `init [--goal TEXT] [--mode MODE] [--agent NAME]...` | Inspect the project and install agent instructions. A goal seeds one task and requirement. Repeat `--agent` for multiple clients. |
| `plan`, `approve "reason"` | Review the draft, including check commands and the previous approved scope. Approval appends a dated revision. |
| `requirement add TEXT`, `task add TEXT [--requirement ID]` | Add an observable criterion or link a task to an existing requirement. |
| `decide "text"` | Record a local decision for the report. |
| `status`, `next`, `context` | Show completion, the next actionable task or a compact handoff. Active work comes first. |
| `before T001`, `after T001` | Start work and capture checkpoints. Finishing runs the task's automated checks. Failed checks keep the task in progress. |
| `checkpoint "label"`, `history`, `diff [ID]` | Save or list recovery points and inspect the working-file delta since a checkpoint. The default diff uses the latest point. |
| `restore ID --preview`, `restore ID --apply` | Inspect changes, then explicitly confirm recovery. A bare restore previews. |
| `review R001 pass review.txt` | Record a human-reviewed result with a nonempty evidence file. Use `fail` for an unsuccessful review. |
| `check`, `report` | Run approved checks or print a read-only Markdown readiness report. |

Commands find the enclosing Be4fter project. New Git projects initialize at the worktree root. Paths in the plan and review commands are relative to that root. Exit code 0 means success, 1 means checks or readiness are incomplete, and 2 indicates an invalid command, invalid project state or operational error.

## Verification and project memory

Each requirement has an ID, title, criterion and a list of command argument arrays. For example, `"checks": [["cargo", "test"], ["cargo", "build", "--release"]]`. An empty list requires human review. An agent records a manual result only when a reviewer has supplied the outcome and evidence. Review commands and their underlying project scripts before executing a blueprint from another source.

Optional `inputs` entries name eligible files or directories. Include the implementation, tests, relevant configuration and lockfiles. Omitting inputs fingerprints the whole eligible project. Use forward slashes. Fingerprints include file names, content and executable mode, independent of Git commits or file timestamps. The report checks freshness again, including the contents of manual evidence. A check that changes its own inputs needs a clean rerun. Command output goes to the terminal. The local evidence record keeps the argument list, exit result, timestamp and fingerprint.

A release needs an approved blueprint, all tasks done and current passing evidence for every requirement. Blueprints keep their approval history in `.be4fter/approvals.json`. Editing a criterion or command makes the plan a draft until the revision is approved. Keep the blueprint, approvals, tasks and config under version control. Detection, decisions, verification results and the process lock live under the ignored `.be4fter/local/`. Run `init` after cloning to provision that checkout.

Review the blueprint and any referenced project scripts in each fresh checkout, then run `approve` before running automated checks. Approval is stored in the private Git worktree directory, or in the current user's local state directory for projects outside Git. Reconfirming an unchanged blueprint preserves its scope history.

The default `auto` mode uses quick for at most one task and one requirement, and standard for larger plans. Strict mode also requires task coverage for every requirement, at least one automated check and Git checkpoints for task transitions. Choose a mode during initialization or edit `.be4fter/config.json` later.

## Checkpoints and recovery

Checkpoints capture eligible working files, including staged, unstaged and untracked work from anyone using the repository. Be4fter hashes the working bytes, builds a tree with a temporary Git index and retains it under `refs/worktree/be4fter/`. The normal branch and index stay intact. The default retention is 20 points per worktree. Adjust `keep_checkpoints` in the config. Expiring a ref lets Git reclaim unreferenced objects during its normal garbage collection.

The file set includes regular files with supported UTF-8 relative paths. Git ignore rules apply even to tracked files. Common credential names, key files, build directories, nested repositories, linked files and Be4fter's own state are excluded. Add project-specific secret locations to Git ignore rules before the first checkpoint. A file with credentials embedded under an ordinary source name can still enter a checkpoint. Outside Git, verification uses built-in exclusions and any explicit requirement inputs.

Restore lists each creation, replacement and removal. Applying it checkpoints the current files before the first write and checks each destination again. A collision with an ignored file, link or directory stops recovery. File-to-directory replacements need manual resolution. If a write fails partway through, the CLI names the pre-restore point. Unix executable bits and file contents are captured. Empty directories, ACLs and extended metadata are outside the snapshot.

## Tests, packaging and token budget

```sh
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
npm run build
npm run test:package
```

The package test installs the generated tarball offline and exercises the greeting example through the installed npm command. The CI matrix builds and tests x64 and ARM64 on Windows, macOS and Linux. It collects six standalone binaries and assembles a single npm tarball with a platform-selecting launcher. The workflow produces downloadable artifacts. Registry publication and public releases are separate maintainer actions.

The v0.4.1 greeting fixture measured 83 tokens for the persistent agent instructions, 293 for the installed skill, 51 for status and 64 for current task context with the `o200k_base` tokenizer. The v0.4.0 skill measured 446 tokens. These are fixture output sizes. Total agent usage is measured separately in the paired session trials. Be4fter itself makes zero model calls and starts no background service.

Reproduce the measurement after a release build. On Windows append `.exe` to the binary path.

```sh
cargo run --manifest-path bench/Cargo.toml --locked --target-dir target/bench -- target/release/be4fter
```
