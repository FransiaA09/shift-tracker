# Session handoff — 2026-12-17 (end of build session 3)

Read this first in the next session, then `CLAUDE.md`, `TASKS.md`, `docs/DECISIONS.md` (D1–D19), `docs/RULES.md`, `docs/api-contract.md` and `api/openapi.json`.

## How the owner wants to work
- **Scope (D18, D19):** a simple app to clock shifts, follow them and estimate expected income. **Not a payroll system.** No leave balances; vacation and sick days are only optional calendar marks with no effect on pay. Monthly close/snapshots and payslip reconciliation were dropped. Prefer the simpler version of any feature; don't propose payroll extras.
- **Light process (D14):** decide small things yourself, keep reports short. Only gates **G2** and **G4** stop for the owner. Ask only about app behaviour or owner actions.
- **Testing:** small targeted tests only (the files or crate you changed, plus typecheck/lint/clippy for what you touched), also before local commits. **The full suite runs once, at the end of Phase 5.** Give delegated agents the same instruction.
- **Never push to GitHub until the owner says the project is finished.** Commit locally. Remote `origin` = github.com/FransiaA09/shift-tracker (private).
- Agents are slow: do small pieces directly; delegate big pieces in parallel only when paths don't overlap (rules = crates/rules, backend = crates/api + migrations + api/openapi.json, frontend = apps/web).
- Write to the owner in Hebrew when they write in Hebrew. Tax numbers live only in `crates/rules/params/2026.json` (now version 2026.4).

## Machine warning
The session crashed twice this round while compiling `shift-api` (exit 137, likely out of memory: 15 GB RAM, Typst adds ~370 crates). Build the API with fewer jobs: `cargo test -p shift-api --locked -j 2` (or `CARGO_BUILD_JOBS=2`), and don't run two cargo builds at once.

## Done this session (commits on `main`, none pushed)
| Area | Result |
| --- | --- |
| Owner answers | Yom Ha'atzmaut paid as a holiday; 7th day of Pesach is one day (D16). Clock hold 1.5 s instead of 3 s (D17). |
| T3.1–T3.4 rules | `tax.rs` (brackets, surtax, credit points), `deductions.rs` (Bituach Leumi, health tax, travel cap flag, monthly net), `combined.rs` (combined + per-employer models behind `MonthlyTaxModel`, split by income share), `annual.rs` (annual liability vs withholding). Hand-checked goldens: ₪12,000 / 2.25 pts → tax ₪971.50; two workplaces 8,800 + 4,200 → net ₪10,854.94. |
| T3.2–T3.4 API | Migration 0008: tax profile per year, `main_employer`, travel history, bonuses (bonus line in `/api/totals`). `GET /api/estimate?month=` and `/api/estimate/year?year=` (no credit points → no tax figure, `missing_inputs`). |
| Security | Origin-secret middleware (ADR-0002): with `SHIFT_API_ORIGIN_SECRET` set, requests without a matching `x-origin-secret` get an empty 404; Caddy adds it in staging, Vercel in production. Runbook section with rotation. |
| API contract | `api/openapi.json` (OpenAPI 3.1, hand-maintained) + drift test `crates/api/tests/openapi.rs`. Change both together. |
| Web Phase 3 | Tax profile in settings, workplace deduction flags + main employer + travel history, bonuses, net-estimate card (combined / per-employer toggle). |
| T4.4 dashboard | "בית" tab `#/home`: this month before/after tax, hours per workplace (week, month), SVG year chart with a data table. Clock stays the landing screen. |
| T4.5 | Yearly view in the totals screen (`#/reports/YYYY`); `GET /api/export?format=json|csv`, `POST /api/import` (empty DB only, round-trip tested); download buttons. |
| T4.3 PDF | `GET /api/months/{YYYY-MM}/pdf` from live data with Typst (`crates/api/assets/month_report.typ`, embedded Noto fonts). Sample checked by eye and by hand (Dec 2026 sample net ₪1,668.70). |
| T4.1 (reduced) | Leave ledger removed (D18). API for day marks: `/api/day-marks` (migration 0009). |
| Dependencies | Typst brings quick-xml 0.38 (RUSTSEC-2026-0194/0195): ignored as unreachable in `deny.toml` and `.cargo/audit.toml` (reason in `docs/requests/deps-backend-engineer-t4.3-typst.md`); `deny.toml` `unmaintained = "workspace"` because Typst pulls 6 unmaintained crates. `cargo deny check` passes. |

Last checks: rules 104 tests pass (after the leave removal); API 91 tests passed before the PDF/export round, and the backend agent's targeted runs of the new API tests (day marks, PDF, export, estimate, migrations, openapi drift) passed. The final API rerun was cut off by the crash, so **run `cargo test -p shift-api --locked -j 2` first next session**. Web: typecheck, lint and all 224 tests pass.

Staging (`infra/compose.staging.yml`, http://127.0.0.1:8180) was last rebuilt before the dashboard, PDF and export work: rebuild it (`docker compose -f infra/compose.staging.yml up -d --build`). The staging test account `smoke` has 6 credit points for 2026 (owner's example value).

## Next work (in order)
1. Rerun the API tests with `-j 2`; fix anything that fails. Rebuild staging.
2. **T4.1 web:** vacation/sick marks on the month calendar (`/api/day-marks`: tap a day → mark vacation or sick, optional workplace and note; show an icon or label on the day; no balances, no pay effect).
3. Show the owner the monthly PDF from staging → **gate G4** = the owner approves the PDF of one real month (D19).
4. T4.6 Release 2 to production — needs the owner's Tailscale + Vercel accounts and backup key first (see below).
5. Phase 5 (T5.1–T5.5): e2e suite, accessibility, security review, Hebrew copy review, clock-change regression + Android check; then **the one full test run** (fmt, clippy, all tests, audit, deny; lint, typecheck, test, build, e2e).
6. Phase 6: cut-over, README/runbook, tech-debt review; **push to GitHub only when the owner says the project is finished.**

## Waiting for the owner
- Try staging (Ctrl+Shift+R; service worker caches old builds): the 1.5 s hold, the dashboard, the estimate, the yearly view, the PDF download.
- **Gate G2:** use Release 1 for one real week and compare totals with their own calculation.
- Enter their real credit points under Settings → פרופיל מס (the estimate shows no figures without them).
- Before production: Tailscale + Vercel accounts, backup key on USB plus `~/.config/shift-tracker/backup-recipient.txt`, then `infra/backup/install-timer.sh production`, create the production user (`infra/runbook.md`).

## Known gaps
- `shift_work_credit_enabled` is stored but the rules have no input for it (not in the estimate).
- The `month_snapshot` and `tax_parameters` tables are unused since D19 (left in place, no drop migration).
- Web types are hand-copied from `api/openapi.json` (no codegen).
- Holidays exist only for 2026–2027; overlapping shifts are a warning, not refused; a rollback across a migration needs the pre-deploy backup restored; the systemd backup timer is untested until the owner installs it.
- Recuperation pay, leave balances: out of scope (D18).
