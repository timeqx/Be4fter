# Reliability measurements

## v0.4.1 compared with v0.4.0

We ran the release builds on separate disposable clones of the same Git and ripgrep revisions listed below. Both versions verified the project, detected a stale result after an edit, restored the original bytes, and preserved the neighboring file, HEAD and Git staging. Each cell is one Windows x64 wall-clock observation.

| Operation | Git v0.4.0 | Git v0.4.1 | ripgrep v0.4.0 | ripgrep v0.4.1 |
| --- | ---: | ---: | ---: | ---: |
| Initialize | 8.83 s | 10.21 s | 3.72 s | 1.36 s |
| Before task | 2.22 s | 0.96 s | 0.43 s | 0.41 s |
| After task with whole-project verification | 32.43 s | 7.74 s | 2.08 s | 2.39 s |
| Verified context | 0.70 s | 0.54 s | 0.18 s | 0.17 s |
| Selective restore preview | 2.25 s | 1.10 s | 0.48 s | 0.47 s |
| Apply selective restore | 2.33 s | 1.27 s | 0.64 s | 0.59 s |

On Git, profiling identified the first content-hash pass as the largest part of task completion. Whole-project checks now hash large inventories with up to eight workers and combine hashes in the same order as v0.4.0. They still independently hash the before and after states. Checkpoints reuse unchanged Git objects. On the smaller ripgrep checkout, task completion varied by 0.31 s in the opposite direction. Repeat `bench/repository.py` with each binary to measure your machine.

### Replaying nine months of ripgrep history

We kept one initialized project and its checkpoint history while checking out ripgrep 14.0.3 (November 28, 2023), 14.1.0 (January 6, 2024), and 14.1.1 (September 8, 2024). At both transitions, a fresh CLI process detected stale evidence. Targeted rechecking restored readiness using the original checkout approval. The initial checkpoint, unrelated edit and Git index survived. This replays historical source changes in one sitting. The approved test exercised Be4fter’s version command, so the result measures Be4fter state continuity independently of ripgrep’s upstream tests.

To repeat, check out 14.0.3 in a local ripgrep clone with all three tags available and run `python bench/repository.py /path/to/ripgrep BINARY --follow-up 14.1.0 --follow-up 14.1.1`. The script works in a disposable clone.

### Two-session Codex handoffs

Codex CLI 0.167.0 ran four fresh sessions on Windows with the same requested model, `gpt-6.2-astra`, the signed-in client configuration and workspace-write sandbox. Each arm implemented a greeting, then a second agent received the same repository after a seeded regression and an unrelated edit. Neither the prompts nor WORK.md named Be4fter. We checked the original test bytes, ran the test independently, and inspected the neighbor, task status, checkpoint history and tool traces.

| Trial | Seconds | Reported input | Cached input | Output | Independent result |
| --- | ---: | ---: | ---: | ---: | --- |
| Ordinary implementation | 32.7 | 123,073 | 105,600 | 379 | Passed |
| Ordinary recovery | 35.4 | 119,069 | 94,848 | 471 | Passed, neighbor preserved |
| Assisted implementation | 47.6 | 204,583 | 177,792 | 722 | Passed, checkpoint command blocked |
| Assisted recovery | 43.9 | 243,377 | 214,528 | 826 | Passed, neighbor preserved, checkpoint command blocked |

Both assisted agents discovered and read the installed project skill and attempted `context`, `before` and `after`. Windows denied write access to the Git checkout lock. Both agents ran the Node test directly. Be4fter retained only the initialization checkpoint and reported zero completed tasks. A subsequent shell-only comparison in the Codex sandbox reproduced the v0.4.0 read failure and confirmed the shared-lock fix could return the task and criterion. Checkpoint creation still requires permission to write Git metadata. A successful **unprompted checkpoint lifecycle inside this sandbox** remains unverified.

Across the paired sessions, reported input plus output was 242,992 ordinary and 449,508 assisted, including cached input. Wall-clock recovery took 35.4 s ordinary and 43.9 s assisted. Both arms repaired the single seeded regression. No prevented regression or token saving was demonstrated. These two sessions per arm occurred on the same day.

To repeat, use a new directory outside the source tree for each arm. Run these twice, once with `MODE` set to `ordinary` and once to `be4fter`, using the same model and binary. Each invocation starts a live session.

```sh
python bench/agent_trial.py codex MODE TRIAL_DIR BINARY --phase first --model MODEL
python bench/agent_trial.py codex MODE TRIAL_DIR BINARY --phase recovery --model MODEL
```

For a multi-week field trial, keep the dated results for each handoff in the same real project. Record the client version, task, whether it used the skill unprompted, independent test outcome and provider counters. Time recovery from the first observed failure to a passing independent test. Count a prevented regression only when an archived failing check identifies a change that was corrected before it shipped. Report total sessions and missing traces alongside the totals. Multi-week field results are still outstanding.

## Original v0.4.0 measurements

## Checkpoints and verification on real repositories

On Windows x64, Be4fter took 0.68 seconds to print verified context in Git’s 4,575-file repository. Completing the task took 37.11 seconds. A narrower requirement input list can reduce the amount of source Be4fter must fingerprint. This experiment used the default whole-project scope.

| Operation, seconds | Git v2.48.0 · 4,575 tracked files | ripgrep 14.1.1 · 213 tracked files |
| --- | ---: | ---: |
| Initialize | 7.856 | 1.482 |
| Approve | 0.110 | 0.124 |
| Before task | 2.217 | 0.436 |
| After task, including verification | 37.112 | 2.475 |
| Verified status | 0.681 | 0.180 |
| Verified context | 0.681 | 0.185 |
| Status after an edit | 0.724 | 0.207 |
| Preview selective restore | 2.253 | 0.502 |
| Apply selective restore | 2.383 | 0.644 |

Each column is one wall-clock run on the same machine, with other work running. Each run used a disposable clone and checked the local Be4fter executable’s version as the approved command. Both runs detected stale evidence after a README edit, restored the exact original bytes and preserved an unrelated new file, the Git index and HEAD. The times cover Be4fter’s operations and exclude compiling either upstream project. [Git revision](https://github.com/git/git/tree/fbe8d3079d4a96aeb4e4529cc93cc0043b759a05) · [ripgrep revision](https://github.com/BurntSushi/ripgrep/tree/4649aa9700619f94cf9c66876e9549d83420e16c)

To repeat, check out one of those revisions locally. From the Be4fter repository run the following, using `target/release/be4fter.exe` on Windows. The script prints JSON and removes its temporary clone.

```sh
cargo build --release --locked
python bench/repository.py /path/to/upstream-checkout target/release/be4fter
```

## Ordinary and Be4fter-assisted agent sessions

Each client received the same broken greeting and the same Node test in two fresh repositories. In the Be4fter run, the repository also contained an approved requirement and task. After each session an independent process ran the greeting test. All four test files matched the original fixture byte for byte. For Be4fter runs it also checked task completion, readiness and checkpoint history.

| Client and mode | Greeting test | Elapsed | Reported input | Cache read / cached input | Reported output | Reasoning |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| OpenCode 2.0.26, ordinary | Passed | 22.6 s | 25,628 | 69,888 | 590 | 84 |
| OpenCode 2.0.26, Be4fter | Passed | 43.3 s | 28,448 | 146,560 | 1,549 | 205 |
| Codex CLI 0.167.0, ordinary | Failed · shell blocked | 14.8 s | 56,280 | 49,280 | 304 | 20 |
| Codex CLI 0.167.0, Be4fter | Failed · shell blocked | 18.8 s | 77,917 | 70,144 | 376 | 18 |

OpenCode used `opencode-go/deepseek-v4.1-flash`. Its Be4fter session used `context`, created before and after checkpoints for T001, and finished with one passing requirement and release readiness. It took 20.7 seconds longer and used more reported input and output than the ordinary session. This single-task trial showed no token savings. It did not measure later handoffs or recovery time.

Codex used its default model. Both isolated client sessions reported a Windows shell permission failure and exited with code zero. The greeting still failed, and the Be4fter run retained only the initial checkpoint. A successful paired Codex lifecycle remains unverified. In the existing Codex development session, Be4fter recorded before and after checkpoints for the v0.2 and v0.3 implementation tasks (T006 and T007), and both changes passed their merged-main checks. That observation used a different task and has no ordinary-session comparison. [v0.2 pull request](https://github.com/timeqx/Be4fter/pull/5) and [v0.3 pull request](https://github.com/timeqx/Be4fter/pull/6). Other client discovery tests are recorded in the [compatibility guide](agent-compatibility.md).

OpenCode counts are sums of its step-finish fields across seven ordinary and eleven Be4fter steps. Codex counts come from its turn-completion event. The clients report cached input and reasoning differently. Compare rows within a client and keep each counter separate.

### Repeat a paired trial

Each invocation starts one live model session and may use account quota. Use a signed-in client with working shell access in disposable repositories. Give each invocation a new directory outside the source tree. The directory retains the project, a private tool trace, stderr and a result summary. Inspect `result.json` for `greeting_passed` and, for Be4fter runs, `ready` and `history`.

```sh
python bench/agent_trial.py opencode ordinary /tmp/ordinary-trial target/release/be4fter --model opencode-go/deepseek-v4.1-flash
python bench/agent_trial.py opencode be4fter /tmp/be4fter-trial target/release/be4fter --model opencode-go/deepseek-v4.1-flash
```

For Codex, use `codex` in the client position. On Windows, use new paths in your temp directory and the `.exe` binary.

## Migration, recovery and packaging

The Rust integration tests load v0.1-format task and configuration files and verify that an existing checkout keeps its approved plan and can complete its task. Another test interrupts a milestone transition, checks that recovery preserves unarchived edits, resumes the named transition and restores an old checkpoint. Run them with `cargo test --locked --test lifecycle`.

A maintainer reported a missing Windows ARM64 binary when attempting to publish from a local checkout. The staging error now points to the all-platform archive from CI. The npm tests cover the diagnostic and install a tarball in a clean consumer project. [Packaging instructions](../CONTRIBUTING.md)
