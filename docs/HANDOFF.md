# Session handoff — 2026-12-16

Read this first in the next session, then `CLAUDE.md`, `TASKS.md`, `docs/DECISIONS.md` (D1–D14), `docs/RULES.md` (light), `docs/api-contract.md`.

## How the owner wants to work (important)
- **Light process (D14):** private hobby app, not max-security. No per-dependency research or write-ups, short reports, decide small things yourself. Only gates **G2** (Release 1) and **G4** (Release 2) stop for the owner.
- Ask only about things that change app behaviour or need the owner's action. Don't ask about naming, wording style, or minor hardening.
- Tax/labour numbers stay in `crates/rules/params/2026.json` with sources, and the maths stays tested.

## State
| Area | State |
| --- | --- |
| Phase 0 | Done. G0 approved. ADRs 0001–0006 accepted. Params v2026.2 (61 verified, 6 unverified listed in the file; conflict C9 open, settle at T4.1). |
| T1.1 workspace + CI | Done locally (Rust 1.100.1 via rustup, D10; `source ~/.cargo/env`). CI workflow written, never run: waits for the owner's private GitHub repo **`shift-tracker`** (D13). No commits yet — make the first commit when the repo exists; ask before pushing. |
| T1.2 schema | Done: 5 reversible migrations, 15 STRICT tables, invariants tested. |
| T1.3 login | **Interrupted mid-work.** Files exist in `crates/api/src/auth/` (account, handlers, password, phrase, session, token) but are **not wired** into `lib.rs`/routes yet. The agent was switching to the light scope (removing throttle migration, origin-secret config, utoipa). Next: finish light T1.3 per `docs/api-contract.md` (login/logout/logout-all/me/change-password/recover + CLI `user create` / `reset-password`), basic tests. Review those files before trusting them (the agent stopped before its own review). |
| T1.4 web shell | Done: Hebrew RTL PWA shell, 69 tests, builds. |
| T1.5 staging | Done locally: `docker compose -f infra/compose.staging.yml up -d --build` → http://127.0.0.1:8180. **Stopped** at handoff. Rebuild after T1.3. Tailscale + Vercel steps for the owner are in `infra/runbook.md`. Caddy adds an `x-origin-secret` header; the light API may ignore it. |
| T2.2 + T2.6 rules | **Interrupted at start.** Only change: `jiff =1.0.3` added to `crates/rules/Cargo.toml` (unused → build warning). Restart the hours engine + gross totals task. |
| Frontend R1 screens | **Interrupted at start**, no files written. Restart: login/recover, workplaces, clock (3-s hold, fingerprint SVG, offline IndexedDB queue), manual entry, calendar (Hebrew date), totals — against `docs/api-contract.md`. |
| Backend R1 endpoints | Not started: workplaces, rates, shifts (idempotent PUT, 409 on second open shift), totals (calls crates/rules), holidays. |

## Last verified (at handoff)
`cargo build --workspace --all-targets` OK (1 warning: unused `jiff`); `cargo test --workspace`: 54 passed; web `pnpm typecheck` OK.

## Next steps (suggested order, run in parallel where possible)
1. Finish light T1.3 (backend) · restart T2.2/T2.6 (rules) · restart frontend R1 screens.
2. Backend R1 endpoints (workplaces, shifts, totals, holidays).
3. Rebuild staging, smoke test end to end, then T2.7 backup (simple), T2.8 PDF spike (Typst first), T2.9.
4. Gate **G2**: owner uses Release 1 for a week.

Owner decisions still open: none blocking. Owner actions pending: create GitHub repo `shift-tracker`; later Tailscale + Vercel accounts.
