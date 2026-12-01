# Be4fter

Be4fter gives your coding agent persistent project memory. When it returns tomorrow, one command shows the goal, the current task and what still needs proof. If a later edit invalidates a passing check, the release report marks that evidence stale.

The local Rust CLI makes **zero model calls**. On the greeting example, its task handoff uses **53 tokens** and its status uses **51 tokens** with the `o200k_base` tokenizer. These measurements cover the CLI output for that fixture.

![A terminal session initializes a greeting project, completes and verifies a task, detects stale evidence after an edit and restores the verified files.](https://raw.githubusercontent.com/timeqx/Be4fter/main/docs/demo.gif)

## Install

```sh
npx be4fter@0.1.0 init
```

For a persistent command use `npm install -g be4fter@0.1.0`. The package includes native binaries for x64 and ARM64 on Windows, macOS and Linux. Linux builds target glibc. [Release downloads](https://github.com/timeqx/Be4fter/releases/tag/v0.1.0)

## Run it locally

From this checkout, build a standalone executable with Rust 1.89 or newer.

```powershell
cargo build --release --locked
.\target\release\be4fter.exe --help
```

On macOS and Linux, use `./target/release/be4fter`. To put the command on your Cargo bin path, run `cargo install --path . --locked`. Git is needed for checkpoints. Planning and verification also work in an ordinary directory. Check commands use the tools installed in the project environment.

The npm launcher supports Node 18 and newer. Build a package for your current machine with `npm run build` followed by `npm pack`. Install the resulting file with `npm install -g ./be4fter-0.1.0.tgz`. A packaged native binary runs directly without a Rust toolchain.

## First project

In the project you want to track, run the following command.

```sh
be4fter init --goal "Greet the reader by name."
```

Initialization inspects the repository, appends a small section to `AGENTS.md` and installs the skill at `.agents/skills/be4fter/SKILL.md`. Rerunning it preserves your blueprint, tasks, custom skill and instructions. A Git worktree gets a baseline checkpoint. In a new folder, run `git init` first if you want recovery from the beginning.

Add more criteria with `be4fter requirement add "A blank name receives a default greeting"`. Link work with `be4fter task add "Handle a blank name" --requirement R002`. When the project has one requirement, you can omit the ID. New requirements start with manual verification. Set `checks` and `inputs` in the blueprint for automated evidence.

For a runnable, single-task example, copy `greet.mjs` and `greet.test.mjs` into a fresh project and copy the two example JSON files into its initialized `.be4fter/` directory. [Greeting fixture](examples/greeting)

```sh
be4fter plan
be4fter approve "Reviewed the greeting criterion and its Node test"
be4fter before T001
be4fter context
be4fter after T001
be4fter check
be4fter report
```

The example finishes with one completed task, one verified requirement and a ready report. Change `greet.mjs` afterward and the report shows stale evidence. Run `check` again to see the new result.

## Everyday commands

| Command | Effect |
| --- | --- |
| `init [--goal TEXT] [--mode MODE]` | Inspect project structure, documentation, stack, Git status and candidate checks. A goal seeds a single task and requirement. |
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

The greeting fixture measured 83 tokens for the persistent agent instructions, 362 for the installed skill, 51 for status and 53 for current task context with the `o200k_base` tokenizer. These counts cover the text emitted for that fixture. Actual agent context also depends on the client and the project text. Be4fter itself makes zero model calls and starts no background service.

Reproduce the measurement after a release build. On Windows append `.exe` to the binary path.

```sh
cargo run --manifest-path bench/Cargo.toml --locked --target-dir target/bench -- target/release/be4fter
```

MIT licensed. [License](LICENSE)

This project tracks its own release in [.be4fter](.be4fter). See the [client compatibility results](docs/agent-compatibility.md), [contributing guide](CONTRIBUTING.md) and [security policy](SECURITY.md).

