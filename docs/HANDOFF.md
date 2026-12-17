# Session handoff — 2026-12-17 (end of build session 4)

Read this first, then `CLAUDE.md`, `TASKS.md` (incl. the Backlog), `README.md`, `docs/DECISIONS.md`, `infra/runbook.md`.

## How the owner wants to work
- Simple app to clock shifts and estimate income; **not a payroll system** (D18, D19). Prefer the simpler version.
- Light process (D14): decide small things yourself, short reports. Only **G2** and **G4** stop for the owner.
- **Speed matters** — the owner finds long waits frustrating. Prefer doing work directly over spawning agents; keep Playwright timeouts short.
- Small targeted tests before commits; the full run is done (see below) and repeats only before production.
- **Never push to GitHub until the owner says the project is finished.** Commit locally only.
- Build the API with `CARGO_BUILD_JOBS=2` / `-j 2` (Typst; machine ran out of memory before). One cargo build at a time.

## Done this session (local commits on `main`)
- API tests rerun: all pass. Staging rebuilt (http://127.0.0.1:8180).
- **T4.1** vacation/sick marks on the calendar (tap a day → mark, edit, delete; label on the day; no pay effect).
- **T5.3** security review (`infra/security-review.md`): 0 critical/high. Fixed: login lock counts only failures for the real username (strangers can't lock the owner out); change-password rate-limited; import ≤ 16 MiB; production deploy refuses a missing origin secret; HSTS/COOP/CORP in Vercel templates.
- **T5.2 / T5.4** accessibility (focus management, contrast fixes) and Hebrew copy review (gender-neutral, consistent terms, LTR isolation of times). Unused shift-work credit checkbox hidden.
- **T5.1** Playwright e2e suite in `tests/e2e/` (27 tests, phone + desktop) against its own stack on port 8181 (`infra/runbook.md` → "End-to-end suite"). Run: `cd tests/e2e && pnpm test` (`pnpm e2e` in apps/web does the same). Found and fixed: credit points could not be cleared.
- **T5.5** DST regression passes (e2e + rules crate). Android/TalkBack check waits for the owner.
- README with the yearly parameter-update procedure (T6.2); tech-debt backlog in TASKS.md (T6.4).
- **Full check run (end of Phase 5): all green** — fmt, clippy, 204 Rust tests, cargo audit, cargo deny; web lint, typecheck, 229 tests, build. Pushed to GitHub at the owner's request.

## Waiting for the owner
1. **Gate G4:** open staging → סיכומים → a real month → "דוח חודשי (PDF)", and approve the PDF.
2. **Gate G2:** use the app for one real week and compare totals with your own calculation.
3. Android phone check (T5.5): the clock hold on the phone, incl. TalkBack double-tap-and-hold.
4. Production (T4.6, T6.1, T6.3): Tailscale + Vercel accounts, backup key on USB, then `infra/deploy.sh production` and `shift-api user create <username>` (runbook).
5. Say "the project is finished" → push to GitHub.

## Next for Claude
- After the owner's accounts exist: T4.6/T6.1 production deploy with the checklist; rebuild the e2e stack images before running e2e.
- Before 2027-01-01: `params/2027.json` + per-year loader (Backlog 1).
