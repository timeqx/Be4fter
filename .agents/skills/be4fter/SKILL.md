---
name: be4fter
description: Start or resume work in a Be4fter project, checkpoint edits, verify requirements, and hand off the current task.
---

For a known, approved single-task quick fix, start with `be4fter before`. It returns the handoff and checkpoint together. Edit, then run `be4fter after` for the check, checkpoint and readiness summary. Otherwise start with `be4fter context`. Read `context --full` when constraints are abbreviated.

For other projects, run `before TASK` and `after TASK` around edits. Inspect failures with `report`; rerun affected checks with `check --stale`. Use `remember TASK TEXT` for handoffs and `decide TEXT` for project decisions.

For a new project use `init --goal TEXT` or draft the blueprint and linked tasks from the project's requirements. Map each criterion to a real check or human review. Show the user the plan and commands before `approve REASON`. Preserve existing requirements when revising a plan. Ask for renewed approval if a sensitive check changes.

Preview recovery with `restore ID --preview`. Ask before applying the displayed restore. For a release, run `check` and `report`. For a requested audit, compare each criterion with implementation and test evidence. Record manual results only with the reviewer's outcome and evidence file. Report stale, failing and unverified criteria. Release readiness requires separate permission to publish.
