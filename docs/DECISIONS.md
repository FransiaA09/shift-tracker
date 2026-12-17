# Decisions (T0.1)

Recorded 2026-12-16 by the conductor. Source: the owner's answers in `docs/plan.md` (Summary table) plus the owner's answers to the open questions on 2026-12-16. Status of every decision: **approved by the owner in writing on 2026-12-16 (gate G0), including the D7 scope change and the removal of email recovery (recovery_email field, recovery_token table, SMTP) from Release 1.**

## Core decisions D1 to D6

| ID | Topic | Decision | Accepted trade-off |
| --- | --- | --- | --- |
| D1 | Platform | Installable PWA: one codebase for phone and computer, Hebrew RTL, offline clock-in. | No native background notifications. |
| D2 | Hosting and access | Rust API + SQLite in one Docker container on the owner's computer, restart policy `unless-stopped`; a tunnel gives the container a stable HTTPS address; Vercel serves the web app and forwards `/api/*` to the tunnel. Accepted outage: up to 7 days, covered by the phone's offline queue. Tunnel provider is chosen in ADR-0002. | App reachable only while the computer is on and the tunnel is up; Vercel and the tunnel provider see API traffic in transit. Alternative (Tailscale, no Vercel) stays documented in ADR-0002. |
| D3 | Employment type | Salaried employee (שכיר) at every workplace; no freelance (עצמאי) income for now. | Freelance needs its own tax model (VAT, advances) if added later. |
| D4 | Accuracy and deductions | No pension or study-fund deductions. Bonuses supported. Output is an **estimate**, calibrated against real payslips; an error margin is accepted (the exact tolerance is fixed at G3 from real payslips). | Not payroll-grade. |
| D5 | Several workplaces | Income of all workplaces is combined and tax is computed on the total; credit points applied once; annual-liability estimate shown separately; per-employer withholding shown only as a comparison view. | Each employer's payslip will differ from the combined estimate. |
| D6 | Sign-in and recovery | One user, username + password, Argon2id hash with a unique salt per password. SHA-256 only for session/recovery token lookup; AES-256-GCM only for backups. **Recovery at start: one-time offline recovery phrase only** (answered 2026-12-16). Email-link recovery is not built in R1; it may be added later via a gate. Emergency reset from the server console stays documented in the runbook. | The phrase can be lost; it must be stored outside the phone (T6.3). No SMTP service and no mailbox dependency. |

## Additional answers (2026-12-16)

| ID | Topic | Decision | Consequence for the plan |
| --- | --- | --- | --- |
| D7 | Work pattern per workplace | Both current workplaces are 24/7 operations with night shifts and can include a six-day week. Each workplace gets a **schedule type** the owner chooses: `shift_based` (24/7, night shifts, five- or six-day week) or `day_five_day` (day shifts, five-day week). | **Scope change, proposed for approval at G0:** the `workplace` table gains `schedule_type`; the hours engine (T2.2) must support night-shift daily thresholds and six-day weekly thresholds; T0.3 must verify the night-shift and six-day-week thresholds. Affects T1.2, T2.1, T2.2. |
| D8 | Test phone | Android. | The 7-day offline queue is tested on Chrome for Android with a persistent-storage request (T2.3, T5.5, T6.3). iOS/Safari eviction rules are out of scope unless the owner adds an iPhone later. |
| D9 | Hebrew date | Show the Hebrew date next to the Gregorian date in the calendar. | Hebrew-calendar conversion is required in R1 (T2.5); the calendar-data choice in the plan becomes mandatory, not optional. |

## Build and parameter decisions (2026-12-16)

| ID | Topic | Decision | Consequence |
| --- | --- | --- | --- |
| D10 | Rust toolchain | Install rustup locally in the owner's home folder (owner's choice over Docker-only builds). Toolchain version pinned by `rust-toolchain.toml` (ADR-0001). | **Deviation from rule 6, accepted by the owner:** new crates' build scripts and proc-macros run on the owner's machine, not first in a container. Mitigation: exact name and maintainer check, `cargo audit` and `cargo deny check` before every new crate, `Cargo.lock` committed, `--locked` builds. CI and the image still build in containers. |
| D11 | Staging in Phase 1 | Run the container locally (localhost) through T1.4; T1.5 stops at the account step and gives the owner setup steps for Tailscale and Vercel, then completes once the owner has logged in. | G1's "sign in on both devices on staging" waits for the owner's accounts. |
| D12 | Parameter conflicts (T0.3) | C1–C5, C7, C8 resolved as the rules-engineer proposed; C6: the law's annual-leave table, converted per week type, editable per workplace; six-day week: per-workplace daily standard, default 8 h (7 h before the weekly rest); travel amount taxable and subject to Bituach Leumi and health tax; shift-work tax credit off unless the owner enables it. | Recorded in `crates/rules/params/2026.json` version 2026.2. Remaining `to_verify` items must be verified before the task that uses them (T2.2, T4.1) and before any production deploy. |
| D13 | Repo name and Hebrew address form | Repository name `shift-tracker` (private). UI Hebrew uses gender-neutral wording (infinitives, nouns, plural-neutral forms) and falls back to masculine singular only where no neutral form reads naturally. Conductor's choice; the owner left both open (2026-12-16). | None for the build. |
| D14 | Light process | Owner, 2026-12-16: "the app does not need to be max private; light the process". Light rules in `docs/RULES.md`; no per-dependency research; minimal security hardening (password hashing and a session cookie stay); only two gates remain: G2 (Release 1) and G4 (Release 2); phases in between run without stopping. Tax numbers stay sourced and tested. | Faster build; less evidence and hardening. |

## Open items (do not block G0)

| Item | Needed by | Status |
| --- | --- | --- |
| At least three recent payslips, amounts only | Phase 3 (T3.5) | To supply |
| Tunnel provider | G0 (ADR-0002) | Proposed in ADR-0002 for owner approval |
| Recovery mailbox address | Only if email recovery is added later | Not needed (D6: phrase only). Never stored in the repository. |

## D15 — Owner's workplace contract overrides the law's hours model (2026-12-16)
Owner statement: weekday overtime after 8 h per shift, 2 h at 125 % then 150 %; weekend window Friday 16:00 to Sunday 04:00 at 150 %, overtime inside it 175 % for 2 h then 200 %; weekly limit 42 h counting every worked hour, past it every hour is overtime (tiers restart each day); a shift belongs to the week of its start date. Implemented as per-workplace contract terms (engine `PayOverrides`, API `rest_window`, `weekly_counts_all_hours`, pay rule `rest_overtime`); law defaults stay for other workplaces. Tests: `crates/rules/tests/contract_hours.rs`. Night shifts: the overtime threshold is set per workplace (`night_day_standard_minutes`, migration 0007); empty = the law's 7 h (owner, 2026-12-16).

## D16 — Holiday pay at the owner's workplace (2026-12-16)
Owner statement: holidays are paid like the weekend: from 16:00 on the eve (the rest window's start time) to 04:00 after the holiday (its end time). Rosh Hashana and Pesach run two days (eve 16:00 to 04:00 after the second day); other holidays one day. Overlap with Shabbat stays 150 % (no double premium); overtime inside follows the rest-overtime tiers. Chanukah (and other observances) pay 100 %. Yom Kippur is treated as an ordinary holiday. Implemented as `HolidayBlock` in the engine, blocks from the API's holiday table (`holidays::rest_blocks`). Yom Ha'atzmaut is in the table as a rest day, so it is paid as a holiday. The seventh day of Pesach is one day, like Shavuot. Both confirmed by the owner on 2026-12-17.

## D17 — Clock hold time 1.5 seconds (2026-12-17)
Owner statement after trying the app: 3 seconds is too long; the press-and-hold on the clock button is 1.5 seconds. Overrides the "3 seconds" in docs/plan.md. Implemented as `HOLD_MS = 1500` in `apps/web/src/components/HoldButton.tsx`; the hint string in he.json says "שנייה וחצי".

## D18 — No leave tracking; vacation and sick days are calendar marks only (2026-12-17)
Owner statement: the app is for clocking shifts, following them and estimating expected income, not a full payroll system. Vacation and sick days are only an optional mark the owner can put on a calendar day; no balances, accrual, entitlement or recuperation tracking, and no effect on pay. The leave ledger built for T4.1 (`crates/rules/src/leave.rs`) was removed; the annual-leave and sick-pay parameters stay in the params file as reference only. Leave details are the conductor's call.

## D19 — Scope trimmed to shifts and expected income (2026-12-17)
Owner choice (same day as D18): keep the monthly Hebrew PDF and the yearly view with CSV/JSON export; drop monthly close with snapshots and revisions (T4.2) and payslip reconciliation (T3.5). The PDF is built from live data for any month. The existing `month_snapshot` and `tax_parameters` tables stay unused (no migration to drop them). The estimate uses the combined model; the per-employer view stays as a second view. Gate G4 becomes: the owner approves the PDF of one real month.
