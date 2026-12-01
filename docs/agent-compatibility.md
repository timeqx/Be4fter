# Agent compatibility

Two client integrations were exercised on Windows x64 for v0.1.0.

| Client | Observed result |
| --- | --- |
| Codex desktop coding session | The installed project skill appeared in the session's skill catalog. The session read it, obtained the active strict-mode task and requirement with `context`, and used the CLI for checkpoints and release checks in the Be4fter repository. |
| OpenCode 2.0.26 | A fresh greeting repository was initialized with a draft blueprint. OpenCode loaded the installed `be4fter` skill through its skill tool and ran `context` and `status` through its shell tool. It correctly reported T001, R001, and a release that was not ready. |

To repeat the read-only smoke test, put the binary on the client's PATH, initialize a disposable repository with `be4fter init --goal "Display a greeting"`, and start a new client session there. Ask it to use the project skill and report the current task, requirement, and readiness. Check the tool trace for the skill read and command results.

Other clients can invoke the same executable. Claude Code, Cursor and Gemini CLI compatibility is unverified for this release.
