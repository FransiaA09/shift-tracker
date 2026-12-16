# Shift tracker (Hebrew, Israel, single user)

Purpose: clock shifts; compute gross and estimated net income under Israeli rules.
Source of truth: `docs/plan.md`. Decisions: `docs/DECISIONS.md`. Rules: `docs/RULES.md`. ADRs: `docs/adr/`.
Stack: Rust (axum, SQLite via sqlx) for the API and the rules crate; TypeScript React PWA;
  single-user username and password login, Argon2id; recovery by one-time offline phrase (D6).

Commands (Rust): cargo fmt --check | cargo clippy -- -D warnings | cargo test --locked | cargo audit | cargo deny check
Commands (web): pnpm install --ignore-scripts | pnpm lint | pnpm typecheck | pnpm test | pnpm e2e | pnpm build

Workflow: read TASKS.md, take the next task, delegate it to its owner agent (.claude/agents/),
  update TASKS.md. Light process (D14): only gates G2 and G4 stop for the owner; keep moving otherwise.
Rules: the light rules in docs/RULES.md apply to every agent. Ask the owner only about app behaviour or owner actions.
Invariants: money in integer agorot; durations in integer minutes; UTC instants, displayed in Asia/Jerusalem;
  closed months immutable (revisions, never edits); at most one open shift.
Language: UI strings in Hebrew only, inside apps/web/src/he.json; code, comments and docs in English.
Never: hard-code a rate outside crates/rules/params; commit secrets; add analytics, ads or third-party scripts;
  store or log a password, recovery phrase or token in readable form; call output tax advice (it is an "estimate").
