---
name: be4fter
description: Use a project's Be4fter CLI to resume approved work, checkpoint edits, gather requirement evidence and report readiness.
---

Start with `be4fter context`. Read the full plan only when the current task or a scope decision requires it. In a new project, run `be4fter init` and use the detected manifests, documentation and test commands to draft the goal, constraints, non-goals, requirements and tasks in the generated JSON files. Give each requirement an observable criterion. Map real tests or builds as argument arrays. Use manual review for criteria that require a person.

For a small change, `init --goal "…"` seeds one requirement and task. Split larger goals into separately verifiable requirements. Use strict mode for a release that needs explicit task coverage and automated checks. Resolve ambiguities that affect acceptance with the user.

Show the proposed scope and commands before approval. Record the user's approval with `be4fter approve "reason"`. Preserve previous requirements when revising a draft and call out any proposed removals. Use `be4fter decide "decision"` for choices made during development.

Run `be4fter before TASK` before editing and `be4fter after TASK` after implementation. Both can capture existing user edits. For additional recovery points use `be4fter checkpoint "label"`. Inspect `history`, `diff ID` and `restore ID --preview` when investigating changes. Obtain the user's permission for the displayed changes before applying a restore.

Use `be4fter check` to run approved commands. Examine failures and stale evidence. Record manual results only from an actual review with its evidence file. Use `report` to distinguish task completion, command results, human review and outstanding requirements. A ready report does not authorize a deployment.

When the user requests an audit, run `be4fter audit`. For each original criterion, locate the implementation, inspect the relevant test and its current result, and identify gaps the test does not cover. Cite file paths or test names. Record a human review only when a person supplies evidence for a manual criterion. Report pass, fail, stale or unverified for each requirement, and distinguish implementation evidence from your assessment.
