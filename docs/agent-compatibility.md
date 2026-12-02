# Agent compatibility

Start in the project root with the Be4fter executable on the client's PATH. Plain `be4fter init` creates `AGENTS.md` and the shared project skill at `.agents/skills/be4fter/SKILL.md`.

### Set up your client

| Client | Command | Project integration |
| --- | --- | --- |
| Claude Code | `be4fter init --agent claude` | `CLAUDE.md` imports `AGENTS.md`. The native `/be4fter` skill directs Claude to the shared workflow. [Claude Code instructions](https://code.claude.com/docs/en/memory) · [Skills](https://code.claude.com/docs/en/skills) |
| Gemini CLI | `be4fter init --agent gemini` | `GEMINI.md` imports `AGENTS.md`. Gemini discovers the shared skill in a trusted workspace. [Context files](https://geminicli.com/docs/cli/gemini-md/) · [Skills](https://geminicli.com/docs/cli/skills/) |
| Codex and OpenCode | `be4fter init` | Both clients use the shared project files. |
| Cursor | `be4fter init` | Cursor Agent reads the project's `AGENTS.md`, which points to the shared workflow. [Project rules](https://cursor.com/docs/context/rules) |
| GitHub Copilot CLI and coding agent | `be4fter init` | Copilot CLI lists the shared skill with `copilot skill list`. For the cloud coding agent, commit the project files and install Be4fter in the agent's execution environment. [Repository instructions](https://docs.github.com/en/copilot/how-tos/configure-custom-instructions/add-repository-instructions) · [Project skills](https://docs.github.com/en/copilot/how-tos/use-copilot-agents/coding-agent/create-skills) |

The `--agent` option is available starting in v0.1.1. In your project, run `be4fter init --agent claude --agent gemini` to enable both. You can add either client to an existing project. Initialization preserves existing instructions, skills and project plans. Commit the generated files to share them with teammates.

### Verification on Windows x64

| Client | Observed result |
| --- | --- |
| Claude Code 2.1.161 | The installed client listed the project command `be4fter` during local session initialization in a fresh repository. This checked native skill discovery without a model request. |
| Gemini CLI 0.71.1 | `gemini skills list` reported the project's Be4fter skill as enabled in a trusted test repository and printed its path. |
| GitHub Copilot CLI 1.0.117 | `copilot skill list` listed Be4fter under project skills in a fresh repository with only the shared setup. |
| Codex desktop coding session (v0.1.0) | The installed project skill appeared in the session's skill catalog. The session read it, obtained the active strict-mode task and requirement with `context`, and used the CLI for checkpoints and release checks in the Be4fter repository. |
| OpenCode 2.0.26 (v0.1.0) | A fresh greeting repository was initialized with a draft blueprint. OpenCode loaded the installed `be4fter` skill through its skill tool and ran `context` and `status` through its shell tool. It correctly reported T001, R001, and a release that was not ready. |
| Cursor and Copilot cloud coding agent | Their documented discovery paths match the generated files. A live session for each remains unverified. |

The v0.4 greeting trial exercised implementation, checkpoints and verification in OpenCode. The separate isolated Codex CLI trial was blocked by Windows shell permissions. [Paired session results and token counts](reliability.md)

In the v0.4.1 handoff trial, both Codex sessions discovered the skill from neutral prompts and passed the greeting test. Their sandbox blocked checkpoint writes. The subsequent read-only lock fix was verified directly in the sandbox. [Session results](reliability.md#two-session-codex-handoffs)

To repeat the read-only smoke test, put the binary on the client's PATH, initialize a disposable repository with `be4fter init --goal "Display a greeting"`, and start a new client session there. Ask it to use the project skill and report the current task, requirement, and readiness. Check the tool trace for the skill read and command results.

In Claude Code, invoke `/be4fter`. In Gemini CLI, check `/skills list` and `/memory show` to inspect the skill and imported instructions.
