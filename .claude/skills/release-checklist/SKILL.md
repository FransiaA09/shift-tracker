---
name: release-checklist
description: Evidence a gate (G0 to G6) or a release must show in the shift-tracker project. Use when closing a task, preparing a gate review, deploying to staging or production, or reviewing a hand-off.
---

# Gate and release evidence

A task or gate is presented only with evidence. "Done" without command output is not done (rule 5).

## Every task
- `TASKS.md` row updated at start (`in-progress`) and end (`review` / `done`) with an evidence pointer.
- The exact commands run and their output (trimmed to the relevant lines, never edited).
- Acceptance criterion from `TASKS.md` quoted and shown met.
- Files changed stay inside the agent's owned paths; other changes are in `docs/requests/`.
- Claims labelled Established / Inference / To verify.

## Every gate
- List of tasks in the phase with status and evidence links.
- Test output: `cargo test --locked`, `cargo clippy -- -D warnings`, `cargo fmt --check`, web lint/typecheck/test, e2e where relevant.
- Audits: `cargo audit`, `cargo deny check`, `pnpm audit`; new dependencies logged in `docs/DEPS.md`.
- Parameter versions: the `crates/rules/params/` file in use, and a count of values by `status` (any value not `verified` is listed by name).
- Screenshots for UI work (phone and desktop viewports, RTL).
- Open conflicts, risks and requests in `docs/requests/`.
- An explicit question to the owner for written approval. Nothing proceeds without it.

## Every deploy (`engineering:deploy-checklist`)
- CI green on the commit; image tagged with the commit SHA.
- No parameter without `verified_at`; deploy refused otherwise.
- Backup taken just before; rollback target identified and rehearsed.
- Staging e2e passed; no-outside-requests check passed; secret scan clean.
- Health check and smoke test after deploy; automatic rollback on failure.
