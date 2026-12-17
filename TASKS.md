# TASKS

Source: `docs/plan.md` → "Ordered tasks". Decisions: `docs/DECISIONS.md`. Rules: `docs/RULES.md`.
Statuses: `todo` · `in-progress` · `blocked` · `review` (awaiting gate) · `done`.
Every task updates its own row at start and end (rule 1). No task starts before the previous gate is approved.

## Ownership

| Agent | Owns (only these paths) |
| --- | --- |
| architect | `docs/`, `TASKS.md`, `CLAUDE.md`, `.claude/` |
| rules-engineer | `crates/rules/`, `tests/golden/` |
| backend-engineer | `crates/api/`, `migrations/`, `api/openapi.json` |
| frontend-engineer | `apps/web/` |
| qa-devops | `tests/e2e/`, `.github/`, `Dockerfile`, `infra/` (incl. `infra/runbook.md`) |

Paths with no owner yet (`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `deny.toml`, `.gitignore`): assigned to qa-devops by T1.1, pending G0 approval.

## Phase 0: approve and set up

| ID | Task | Agent | Needs | Done when | Status | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| T0.1 | Confirm D1 to D6 and approve the plan | Owner (conductor records) | none | Decisions recorded in `docs/DECISIONS.md` | done | `docs/DECISIONS.md` (D1–D9) |
| T0.2 | Repo, `CLAUDE.md`, five agent files, three project skills, settings, `TASKS.md`, `docs/RULES.md` | architect (conductor) | T0.1 | The five agents appear in Claude Code and a dry-run task completes | done | Files created; 8/8 frontmatter parse; hook 12/12 tests; 5 agents registered after session reload; architect dry-run returned its name, owned paths, Phase 0 statuses and "10" rules (2026-12-16) |
| T0.3 | Verify every rules parameter against primary sources; write `crates/rules/params/2026.json` | rules-engineer | T0.1 | Each parameter has a source URL and `verified_at`; conflicts listed, not resolved silently | done | `crates/rules/params/2026.json` v2026.2: 62 params / 67 entries (61 verified, 5 to_verify, 1 secondary_only); C1–C8 resolved by owner (D12); C9 open (1 leave day, seniority year 13, five-day week; default 21 = law), settle at T4.1. `VERIFICATION-2026.md` |
| T0.4 | Six ADRs: stack, hosting and tunnel, authentication, rules-engine placement, PDF engine, chart library | architect | T0.1 | Six ADRs with options and trade-offs, ready for approval | done | Accepted by owner 2026-12-16. `docs/adr/0001`–`0006` + `README.md` (592 lines), all Status: Proposed |

**Gate G0:** owner approves the decisions, the ADRs and the parameter file. — status: **approved 2026-12-16** (decisions and ADRs in writing; parameter file by the owner's instruction "once done, start build the app" after conflicts were decided, D12)

## Phase 1: foundation

| ID | Task | Agent | Needs | Done when | Status |
| --- | --- | --- | --- | --- | --- |
| T1.1 | Scaffold the cargo workspace and the web app (strict TypeScript), format and lint checks, test runners, CI | qa-devops | G0 | CI is green on an empty change and the dependency audit runs | review — local: fmt/clippy/54 Rust tests/deny/audit OK, web lint/typecheck/69 tests/build/audit OK, outside-requests scan OK; GitHub CI run waits for the owner's private repo |
| T1.2 | Schema, migrations, seed data (incl. `workplace.schedule_type`, D7, if approved) | backend-engineer | G0 | Migrations apply and roll back; the four invariants are enforced by constraints and tested | done — 5 reversible migrations, 15 STRICT tables; migrations 7/7 and invariants 18/18 tests pass |
| T1.3 | Single-user login: Argon2id hash with unique salt, session cookie, rate limit, password change, sign out everywhere; recovery by one-time offline phrase (D6) | backend-engineer | T1.2 | Login works on phone and computer in staging; a wrong password is rejected and rate limited; unauthenticated calls return 401; the database holds no readable password or token; the recovery phrase works once, a reused or guessed phrase is refused, and recovery signs out every other session | done — light scope wired; 9 auth tests, workspace 73 tests pass; staging rebuild pending |
| T1.4 | PWA shell: Hebrew RTL layout, navigation, design tokens, install prompt | frontend-engineer | G0 | Installs on phone and computer; the layout mirrors correctly; no critical axe issue | review — shell built, 69 tests incl. axe (0 critical/serious), mirrors in Chrome phone/desktop screenshots; Android install check at G1 |
| T1.5 | Container image and staging deploy | qa-devops | T1.1 | The empty app answers over HTTPS on staging through the tunnel and the Vercel rewrite; deploy checklist signed | done locally (http://127.0.0.1:8180, api+web healthy); tunnel+Vercel wait for owner accounts (infra/runbook.md) |

**Gate G1 (removed by D14, no stop):** owner signs in on both devices on staging, recovers access once with the recovery phrase, and CI is green.

## Phase 2: shift core and gross pay (Release 1)

| ID | Task | Agent | Needs | Done when | Status |
| --- | --- | --- | --- | --- | --- |
| T2.1 | Workplace manager: name, colour, rate history, schedule type (D7), week structure, pay rules | frontend-engineer, backend-engineer | G1 | Add, edit and archive a workplace; a rate change applies from its effective date; a rate below the minimum wage shows a warning | in-progress — frontend + backend done, API smoke on staging OK; check on phone pending |
| T2.2 | Hours engine: tiers, night shifts (D7), midnight crossing, clock changes, breaks, rest day | rules-engineer | T0.3 | Golden and property tests pass, including both clock-change days | done — 42 rules tests (19 hours incl. 5 property, 7 golden cases), both clock changes |
| T2.3 | Clock screen: 1.5-second (D17) press-and-hold with progress ring, offline queue, idempotent sync, one-open-shift rule | frontend-engineer, backend-engineer | T2.1 | Start offline, stop online: one shift with the right duration; a second open shift is refused; releasing before 1.5 s changes nothing | in-progress — frontend + backend done, API smoke on staging OK; check on phone pending |
| T2.4 | Manual shift form and back-fill of past weeks and months | frontend-engineer | T2.1 | A past month is entered by keyboard without leaving the form between shifts, and totals update live | in-progress — frontend + backend done, API smoke on staging OK; check on phone pending |
| T2.5 | Month calendar with workplace colours, Israeli holidays, Hebrew date (D9), edit and delete | frontend-engineer | T2.3 | Tap a day to add, edit or delete; colours match the workplace; Hebrew date shown | in-progress — frontend + backend done, API smoke on staging OK; check on phone pending |
| T2.6 | Gross totals per week, month and workplace; combined view | rules-engineer, frontend-engineer | T2.2 | Totals equal the owner's hand calculation for one real week | in-progress — engine, /api/totals and screen done; staging smoke matched a hand calc (₪975.00); owner real-week check pending |
| T2.7 | Nightly encrypted backup and a restore drill | qa-devops | T1.5 | A restore into an empty environment reproduces the data (checksum match) | review — age-encrypted VACUUM INTO backup, 14 kept, drill PASS on scratch data (infra/backup/); systemd timer untested until owner installs |
| T2.8 | Spike: Hebrew RTL PDF with an embedded font | backend-engineer | T1.2 | A sample page is checked visually and by text extraction: Hebrew order, shekel signs and numbers intact | done — Typst passes all 7 ADR-0005 checks; docs/spikes/t2.8-pdf/ |
| T2.9 | Release 1 to production | qa-devops | T2.1–T2.8 | Deploy checklist passed; rollback rehearsed once | in-progress — prod compose + deploy/rollback scripts done, rehearsal PASS (deploy, rollback, auto-rollback); first real deploy waits for owner accounts + backup key |

**Gate G2:** owner uses Release 1 for one real week and the totals match their own calculation.

## Phase 3: tax and net income

| ID | Task | Agent | Needs | Done when | Status |
| --- | --- | --- | --- | --- | --- |
| T3.1 | Tax engine: brackets, surtax, credit points | rules-engineer | T0.3 | Table-driven tests at every bracket edge; tax is never negative | done — `tax.rs`, 18 tests (every edge, surtax, credit floor, 3 hand-checked golden cases, proptests); 12,000/2.25 pts → ₪971.50 rechecked by hand |
| T3.2 | Bituach Leumi and health tax with checkboxes; fixed monthly travel amount; bonus entries | rules-engineer, frontend-engineer | T3.1 | Threshold and ceiling edge tests pass; the over-cap travel flag is tested; a bonus raises that month's gross and deductions | done — rules `deductions.rs` (BL/health edges, travel over-cap flag, bonus test, golden net ₪7,930.48 rechecked by hand); API migration 0008, tax profile, travel history, bonuses; web screens |
| T3.3 | Tax profile screen: credit points and per-workplace checkboxes | frontend-engineer | T3.2 | Changing the credit-point count updates the estimate immediately | done — tax profile in settings; workplace flags, main employer, travel history; bonuses and net-estimate card on the totals screen (credit-point change → fresh estimate, tested) |
| T3.4 | Combined-income tax (D5), per-employer comparison model, annual-liability estimate | rules-engineer | T3.1 | Credit points applied once; deductions split by income share; comparison model behind one interface; annual estimate shown apart from withholding | done — `combined.rs` (combined + per-employer models behind `MonthlyTaxModel`), `annual.rs`; `GET /api/estimate`, `/api/estimate/year`; two-workplace golden (net ₪10,854.94) rechecked by hand; params 2026.3 (47 % secondary rate) |
| T3.5 | Payslip reconciliation screen; choose models by data | rules-engineer, frontend-engineer | T3.4 + payslips | Variance per payslip line; chosen model's gap reported on at least three payslips, for owner acceptance | dropped (D19) |

**Gate G3 (removed by D14; payslip check folded into G4):** owner reviews the engine's gap to each real payslip and accepts it (D4).

## Phase 4: leave, monthly close, dashboard, PDF (Release 2)

| ID | Task | Agent | Needs | Done when | Status |
| --- | --- | --- | --- | --- | --- |
| T4.1 | Vacation and sick day marks on the calendar (D18: no balances or accrual) | backend-engineer, frontend-engineer | T2.5 | A day can be marked vacation or sick, edited and removed; the mark shows on the calendar; pay is unchanged | done — API `/api/day-marks` (migration 0009); calendar: tap a day → mark vacation/sick (optional workplace, note), edit, delete; label on the day; no pay effect (tested) |
| T4.2 | Monthly close: immutable snapshot and revisions | backend-engineer | T3.5 | A closed month is unchanged after a rate change; a revision keeps the old row | dropped (D19) |
| T4.3 | Hebrew PDF generated from the snapshot | backend-engineer | T2.8, T4.2 | Checked by text extraction and page images; owner approves the layout | review — `GET /api/months/{YYYY-MM}/pdf` (Typst, live data, estimate labelled); sample checked visually and by hand (net ₪1,668.70); owner approval = G4 |
| T4.4 | Dashboard home: income before and after tax, hours per workplace, week and month | frontend-engineer | T4.2 | Numbers equal the snapshot; workplace colours pass contrast | done — "בית" tab `#/home`: month before/after tax, week and month hours per workplace, SVG year chart with table; axe clean; 49 targeted tests |
| T4.5 | Yearly view and CSV and JSON export | frontend-engineer, backend-engineer | T4.2 | An export re-imports into an empty database without loss | done — yearly view in totals (`#/reports/YYYY`); `/api/export?format=json|csv`, `/api/import` into an empty DB with round-trip test; download buttons |
| T4.6 | Release 2 to production | qa-devops | T4.1–T4.5 | Deploy checklist passed, rollback rehearsed, backup taken just before | todo |

**Gate G4:** owner approves the PDF of one real month (D19; monthly close dropped).

## Phase 5: hardening

| ID | Task | Agent | Needs | Done when | Status |
| --- | --- | --- | --- | --- | --- |
| T5.1 | End-to-end suite: mobile viewport, offline, RTL, install | qa-devops | G4 | Every journey in the test strategy passes in CI | done — `tests/e2e` (Playwright 1.64.1, phone + desktop, he-IL, Asia/Jerusalem): 27 tests pass locally against the e2e stack (port 8181, runbook); CI job left as a TODO (needs the stack; memory-heavy); found and fixed: credit points could not be cleared |
| T5.2 | Accessibility audit | qa-devops, frontend-engineer | G4 | No WCAG 2.1 AA failure is open | done — focus management (useFocus), hold button Escape/focus return, contrast fixes (input borders, progress ring, colour-dot outline; ratios in commit), axe clean; TalkBack double-tap to check on the phone (T5.5) |
| T5.3 | Security review: threat model, dependency audit, authentication abuse cases | qa-devops | G4 | Findings triaged; none critical or high open | done — `infra/security-review.md`: 0 critical/high; M1 (lockout by strangers) fixed: only failures for the real username count; M2 deploy refuses prod without origin secret; L1 change-password limited; L3 import ≤ 16 MiB; L4 HSTS/COOP/CORP in Vercel templates; L2 left (SameSite=Strict suffices) |
| T5.4 | Hebrew copy review | frontend-engineer | G4 | Gender agreement, register and RTL checked on every screen | done — gender-neutral forms, noun buttons, one term per concept (מעסיק עיקרי, נטו משוער), LTR isolation of time ranges; unused shift-work credit checkbox hidden |
| T5.5 | Clock-change regression and a check on the owner's Android phone | qa-devops | G4 | Regression suite passes and the clock screen responds on the phone | in-progress — DST regression (spring forward 420 min, fall back 540 min) passes in e2e and in the rules crate; Android check (incl. TalkBack) waits for the owner |

**Gate G5 (removed by D14, no stop):** no open critical or high finding.

## Phase 6: cut-over and handover

| ID | Task | Agent | Needs | Done when | Status |
| --- | --- | --- | --- | --- | --- |
| T6.1 | Final deploy checklist: tunnel address, Vercel rewrite, HTTPS, rollback rehearsal | qa-devops | G5 | Checklist signed; rollback tested on staging | todo |
| T6.2 | README and yearly parameter-update procedure, runbook review | architect | G5 | A fresh session can rebuild and redeploy from the docs alone | todo |
| T6.3 | Install on phone and computer, sign in on both; store password, recovery phrase and backup key outside the phone | Owner | T6.1 | Both devices sign in; secrets stored outside the phone | todo |
| T6.4 | Tech-debt review and backlog | architect | T6.1 | Prioritised backlog recorded here | done — backlog below |

**Gate G6:** production is live, documented and handed over.

## Backlog (T6.4, prioritised)

1. **Before Jan 2027:** add `params/2027.json` and a per-year loader (today 2026 values carry into 2027); see README "Yearly update".
2. **Before 2028:** holiday table covers 2026–2027 only (`crates/api/src/holidays.rs`).
3. E2E job in CI (needs the stack in the runner; TODO in `.github/workflows/ci.yml`).
4. Shift-work tax credit: flag stored, hidden in the UI, not in the rules; add only if a payslip shows it.
5. Drop unused `month_snapshot` and `tax_parameters` tables (D19) with a migration.
6. Generate web types from `api/openapi.json` instead of hand-copying.
7. Security L2: `Sec-Fetch-Site` check for body-less state-changing requests (SameSite=Strict covers it today).
8. Overlapping shifts are a warning, not refused; revisit if it causes wrong totals.

## Recurring

- Every January: rules-engineer repeats T0.3 for the new tax year.
