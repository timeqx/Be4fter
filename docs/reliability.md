# Reliability measurements for v0.4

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
