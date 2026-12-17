# Session handoff — 2026-12-16 (end of build session 2)

Read this first in the next session, then `CLAUDE.md`, `TASKS.md`, `docs/DECISIONS.md` (D1–D16), `docs/RULES.md`, `docs/api-contract.md`.

## How the owner wants to work
- **Light process (D14):** private hobby app. Decide small things yourself, keep reports short. Only gates **G2** and **G4** stop for the owner. Ask only about app behaviour or owner actions.
- **Never push to GitHub until the owner says the project is finished.** Commit locally at the end of each round. Remote: `origin` = github.com/FransiaA09/shift-tracker (private); local identity is set for this repo only.
- **Testing:** run only small targeted tests for what changed, also before local commits. The full suite runs once, at the end of Phase 5 (owner, 2026-12-17). Give delegated agents the same instruction.
- Agents are slow: do small or focused pieces directly; delegate big pieces and run them in parallel only when their paths don't overlap.
- Write to the owner in Hebrew when they write in Hebrew.
- Tax/labour numbers live only in `crates/rules/params/2026.json`. Contract terms are per-workplace data the owner enters.

## Done this session (7 local commits on `main`, none pushed)
| Area | Result |
| --- | --- |
| T1.3 login | Light scope wired: Argon2id, hashed session tokens and recovery phrase, 5-fail lockout, CLI `user create` / `reset-password` (needs a TTY: `docker compose … exec -it api shift-api …`). |
| T2.2 + T2.6 engine | Hours engine: tiers, night days, midnight crossing, both clock changes, rest window; gross totals per day, week, month and workplace (integer agorot). |
| R1 API | Workplaces (archive/unarchive), rates (POST/PATCH/DELETE), shifts (idempotent PUT, 409 second open shift, 410 deleted), holidays 2026–2027, totals by month or from/to, minimum wage. |
| R1 web | Login/recover, settings, workplaces, clock (3 s hold, offline queue), manual back-fill, calendar with Hebrew date, totals, **week view** `#/week/YYYY-MM-DD` with server totals and inline editing, typed `TimeField` (no time pickers), **visual refresh** (light/dark), rate editing in the workplace form and history. |
| D15 owner contract | Per-workplace terms: rest window (owner: Fri 16:00 → Sun 04:00), 175/200 % overtime in the rest window, 42 h week counting every hour, Friday standard, **night-shift overtime threshold per workplace** (`night_day_standard_minutes`, migrations 0006–0007). The owner's examples are tests (`crates/rules/tests/contract_hours.rs`). |
| D16 holidays | Holidays paid like the weekend window: eve at the window start (16:00) to the window end (04:00) after the holiday. Rosh Hashana and Pesach count as two days; Chanukah and other observances pay 100 %; Yom Kippur is an ordinary holiday; overlap with Shabbat stays 150 %. |
| T2.7 backup | age-encrypted `VACUUM INTO` snapshots, 14 kept, restore drill PASS on scratch data (`infra/backup/`). |
| T2.8 PDF spike | Typst passes all 7 ADR-0005 checks (`docs/spikes/t2.8-pdf/`). Note: wrap numbers in LTR boxes. |
| T2.9 prep | `infra/compose.production.yml`, `deploy.sh` (backup first, build from the commit, auto-rollback), `rollback.sh`; rehearsed. Unverified parameters only produce a warning (D14). |

Last full run: Rust **121 passed** (fmt, clippy, deny, audit clean); web **180 passed**, lint, typecheck and build OK. Staging was rebuilt and API smoke-tested: hand calculations matched (₪975.00; owner's weekly example ₪3,600.00).

## Left to do
**Owner answers 2026-12-17:** Yom Ha'atzmaut is paid as a holiday; the seventh day of Pesach is one day. Both match the code (recorded in D16).

**Owner actions:**
- Open http://127.0.0.1:8180 with **Ctrl+Shift+R** (the service worker caches old builds) and try the new design, the week view and the time fields. Test login: `smoke` / password in the session scratchpad (throwaway account); create a real account with `docker compose -f infra/compose.staging.yml exec -it api shift-api user create <name>`. Staging holds smoke test data and can be wiped on request.
- In the workplace's "תנאי שכר לפי חוזה" section enter the contract: window Fri 16:00 → Sun 04:00, 125/150 split after 2 h, rest 150, rest overtime 175/200, 42 h, every hour counted, day before rest = 8 h, night hours as the workplace pays.
- Before production: Tailscale + Vercel accounts, backup key on USB plus `~/.config/shift-tracker/backup-recipient.txt`, then `infra/backup/install-timer.sh production`, and create the production user (`infra/runbook.md`).

**Next work (in order):**
1. Act on the owner's feedback after their staging tryout. Check on a real Android phone: calendar width with the week column, dark mode, the clock hold.
2. First real production deploy (`infra/deploy.sh production`) once the accounts exist; then T2.9 done.
3. **Gate G2:** the owner uses Release 1 for one real week and compares totals with their own calculation (T2.6 "done when").
4. After G2, Phase 3: T3.1 tax engine (brackets, surtax, credit points), T3.2 Bituach Leumi and health tax, travel, bonuses, T3.3–T3.5.
5. Phase 4: leave ledger (T4.1, conflict C9), monthly close and snapshot (T4.2), Hebrew PDF from the snapshot with Typst (T4.3), dashboard, yearly view and export; gate G4.
6. Phase 5–6: e2e suite, accessibility, security review, Hebrew copy review, cut-over; **push to GitHub only at the end**, after which CI runs for the first time (T1.1 evidence).

**Known gaps:** no `api/openapi.json` (web types written by hand); a rollback across a migration needs the pre-deploy backup restored; the systemd backup timer is untested until the owner installs it; holidays exist only for 2026–2027; overlapping shifts are a warning, not refused.
