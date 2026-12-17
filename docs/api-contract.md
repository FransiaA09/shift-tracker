# API contract (Release 1, plus Release 2: estimate inputs, day marks, monthly PDF, export)

All JSON. Money in integer agorot, durations in integer minutes, instants as ISO-8601 UTC strings (`2026-12-16T06:00:00Z`), dates `YYYY-MM-DD`, months `YYYY-MM`. All routes except `/api/health` and `/api/auth/login|recover` need the session cookie (401 otherwise). Origin secret (ADR-0002): when the server has `SHIFT_API_ORIGIN_SECRET` set (and optionally `SHIFT_API_ORIGIN_SECRET_PREVIOUS` during rotation), every request, `/api/health` included, must carry `x-origin-secret` with one of those values, else `404` with an empty body before any route or session logic. The front adds it (Vercel rewrite in production, Caddy in local staging); the browser never sees it. Unset = no check (local development, tests). Errors: `{ "error": "<code>", "message": "<english>" }`; the web app maps codes to Hebrew.

Machine-readable contract: `api/openapi.json` (OpenAPI 3.1, static, cookie auth `__Host-session`; paths, methods, bodies, responses, error codes). `crates/api/tests/openapi.rs` fails when a route in `crates/api/src/routes.rs` or the live router has no matching path + method in it, or the other way round, and on a dangling `$ref`. Change a route → update both files in the same change; this page stays the narrative (rules, defaults, edge cases).

## Auth (T1.3)
- `POST /api/auth/login` `{username, password}` → 204 + cookie
- `POST /api/auth/logout` → 204 · `POST /api/auth/logout-all` → 204
- `GET /api/auth/me` → `{username}`
- `POST /api/auth/change-password` `{current_password, new_password}` → 204
- `POST /api/auth/recover` `{username, recovery_phrase, new_password}` → `{new_recovery_phrase}`

## Common
- Instants: send `YYYY-MM-DDTHH:MM:SSZ` (an offset such as `+02:00` and milliseconds are also accepted; sub-seconds are dropped). Responses always use `YYYY-MM-DDTHH:MM:SSZ`.
- `*_bp` is basis points everywhere: `12500` = 125 %.
- Status codes: 422 invalid input (`invalid_body` for wrong JSON/unknown fields, otherwise a specific code), 401 `unauthenticated`, 404 `*_not_found`, 409 `open_shift_exists`, 410 `shift_deleted`, 415 non-JSON body, 429 `too_many_attempts`.

## Workplaces (T2.1)
`Workplace = { id, name, colour (#rrggbb, lowercased), schedule_type ("shift_based"|"day_five_day"), week_days (5|6; 5 for day_five_day), start_date, daily_standard_minutes (int|null), daily_standard_before_rest_minutes (int|null), rest_window (RestWindow|null), weekly_counts_all_hours (bool), night_day_standard_minutes (int|null), travel_enabled, travel_monthly_agorot, ni_enabled, health_enabled, shift_work_credit_enabled (bool), main_employer (bool), archived (bool), current_rate_agorot (int|null), below_minimum_wage (bool), pay_rules: PayRule[] }`
- Contract terms (owner decision 2026-12-16; engine fields of `shift_rules::PayOverrides` / `WorkplaceRules`): `daily_standard_before_rest_minutes` = six-day week, the day before the rest day (null = law, 7 h). `RestWindow = { start_day, start_minute, end_day, end_minute }`, days 0 = Sunday … 6 = Saturday, minutes 0..1439, local time, end exclusive, may wrap past Saturday (e.g. Friday 16:00 → Sunday 04:00 = `{5, 960, 0, 240}`); null = the whole Saturday. `weekly_counts_all_hours`: every worked hour counts towards the weekly standard and past it every hour is overtime (default false = law). `night_day_standard_minutes`: regular minutes of a night shift before overtime starts, per workplace (owner, 2026-12-16); null = the law (7 h). All four are optional in POST/PUT bodies; absent on PUT = keep.
- `current_rate_agorot` is the rate in force today (Asia/Jerusalem); future-dated rates are ignored. `below_minimum_wage` compares it with the minimum hourly wage in force today (from crates/rules/params); false when there is no current rate.
- `PayRule = { kind ("daily_overtime"|"weekly_overtime"|"rest_day"|"rest_overtime"|"night"|"holiday"), after_minutes (int|null), percent_bp }`. `rest_overtime`: tiers for overtime inside the rest window, same shape as `daily_overtime` (e.g. 17500 from 0, 20000 from 120); absent = max(tier, rest rate), flagged unverified. Kinds not listed use the law's defaults. `daily_overtime`: tiers in order; `after_minutes` = overtime minutes into the day where the tier starts (first 0, strictly increasing); `percent_bp` = the tier's rate. `weekly_overtime` (≤1): `after_minutes` = weekly standard. `rest_day` (≤1): rate in the weekly rest. `night` (≤1): premium added in the night window. `holiday` (≤1): stored, not used yet. `after_minutes` must be null for non-overtime kinds.
- `GET /api/workplaces` → `Workplace[]` (archived included, flagged)
- Net-estimate inputs (T3.2): `ni_enabled` / `health_enabled` = Bituach Leumi / health tax deducted at this workplace. `shift_work_credit_enabled` = shift-work tax credit (D12, off by default). `main_employer` = credit points claimed here (form 101); at most one workplace, setting it `true` clears it elsewhere; used only by the per-employer comparison (D5). `travel_monthly_agorot` = the travel amount in force today, from the travel history below (0 when none); counted only while `travel_enabled`. In POST/PUT bodies `travel_monthly_agorot`, `shift_work_credit_enabled` and `main_employer` are optional (absent = keep; false/0 on create). A positive `travel_monthly_agorot` on create starts the travel history at `start_date`; a different amount on PUT is written to the history from the first day of the current month (or from the in-force entry's date when that is later).
- `POST /api/workplaces` `{name, colour, schedule_type, week_days, start_date, daily_standard_minutes?, daily_standard_before_rest_minutes?, rest_window?, weekly_counts_all_hours?, night_day_standard_minutes?, travel_enabled, travel_monthly_agorot?, ni_enabled, health_enabled, shift_work_credit_enabled?, main_employer?, pay_rules?}` → 201 `Workplace`
- `PUT /api/workplaces/{id}` (same body) → `Workplace`. `pay_rules` absent = keep; present = replace all.
- `POST /api/workplaces/{id}/archive` → 204 · `POST /api/workplaces/{id}/unarchive` → 204 (both idempotent)
- `GET /api/workplaces/{id}/rates` → `[{effective_from, hourly_rate_agorot, below_minimum_wage}]` oldest first (`below_minimum_wage` here is against the minimum in force on `effective_from`)
- `POST /api/workplaces/{id}/rates` `{effective_from, hourly_rate_agorot}` → 201 `Workplace`. Posting an existing date replaces its rate (idempotent).
- `PATCH /api/workplaces/{id}/rates/{effective_from}` `{hourly_rate_agorot}` → 200 `Workplace`, 404 `rate_not_found`
- `DELETE /api/workplaces/{id}/rates/{effective_from}` → 204, 404 `rate_not_found`
- `GET /api/workplaces/{id}/travel` → `[{effective_from, monthly_amount_agorot}]` oldest first. The amount for a month is the entry in force on the month's last day; `0` stops travel from that date.
- `POST /api/workplaces/{id}/travel` `{effective_from, monthly_amount_agorot}` → 201 `Workplace` (an existing date is replaced; idempotent). 422 `invalid_date`, `invalid_amount`.
- `PATCH /api/workplaces/{id}/travel/{effective_from}` `{monthly_amount_agorot}` → 200 `Workplace`, 404 `travel_not_found`
- `DELETE /api/workplaces/{id}/travel/{effective_from}` → 204, 404 `travel_not_found`
- `GET /api/minimum-wage[?date=YYYY-MM-DD]` → `{date, effective_from, hourly_agorot, monthly_agorot, params_version}` (default today; 404 if params hold no figure)

## Shifts (T2.3, T2.4, T2.5)
`Shift = { id (client UUID v4, lowercase), workplace_id, start_utc, end_utc (null while running), break_minutes, source ("clock"|"manual"), note (string|null), updated_at }`
- `PUT /api/shifts/{id}` (Shift minus updated_at; `id` in the body optional, must match) → 201 `Shift` when created, 200 when updated or unchanged — **idempotent upsert**; the offline queue replays it safely. Start the clock = PUT with `end_utc: null`; stop = PUT of the same id with `end_utc`.
  - 409 `{error:"open_shift_exists", message, open_shift_id}` if it would create a second open shift.
  - A PUT with `end_utc: null` for an already-closed shift (late replay of the start) returns the stored shift unchanged; a closed shift is never reopened.
  - 410 `shift_deleted` for a deleted id (the queue should drop that item).
  - 422 codes: `invalid_id`, `id_mismatch`, `unknown_workplace`, `invalid_instant`, `invalid_range` (end ≤ start), `shift_too_long` (> 48 h), `break_too_long` (> 1440 or > shift), `invalid_note` (> 2000 chars; blank note becomes null).
- `DELETE /api/shifts/{id}` → 204 (soft delete; idempotent, also for an id the server never saw)
- `GET /api/shifts?from=YYYY-MM-DD&to=YYYY-MM-DD` → `Shift[]` whose start falls on those Asia/Jerusalem dates (inclusive), oldest first; may cross months and years; at most 366 days.
- `GET /api/shifts/open` → `Shift` or JSON `null`

## Tax profile (T3.2, T3.3)
`TaxProfile = { tax_year, credit_points_hundredths (int|null; 225 = 2.25 points; null = not entered) }`
- `GET /api/tax-profile` → `TaxProfile[]` stored years, oldest first
- `GET /api/tax-profile/{year}` → `TaxProfile` (404 `not_found` for a year outside 2000–2100)
- `PUT /api/tax-profile/{year}` `{credit_points_hundredths}` → 200 `TaxProfile`; idempotent upsert. 422 `invalid_credit_points` (0–10000).

## Bonuses (T3.2, D4)
`Bonus = { id, workplace_id, month (YYYY-MM, the month whose income it belongs to), paid_on (YYYY-MM-DD inside month | null), amount_agorot (> 0), note (string|null) }`
- `GET /api/bonuses[?month=YYYY-MM | ?year=YYYY][&workplace_id=N]` → `Bonus[]` (not deleted), by month, workplace, id. 422 `invalid_query`.
- `POST /api/bonuses` `{workplace_id, month, amount_agorot, paid_on?, note?}` → 201 `Bonus`
- `PUT /api/bonuses/{id}` (same body) → 200 `Bonus`; full replace, idempotent. 404 `bonus_not_found` (unknown or deleted).
- `DELETE /api/bonuses/{id}` → 204 (soft delete, idempotent); 404 `bonus_not_found` for an id that never existed.
- 422 codes: `invalid_month`, `invalid_date` (paid_on outside month), `invalid_amount` (1 to 100,000,000), `unknown_workplace`, `invalid_note` (> 2000 chars; blank becomes null), `invalid_body`.

## Totals (T2.6) — computed by crates/rules
- `GET /api/totals?month=YYYY-MM` (or `?from=YYYY-MM-DD&to=YYYY-MM-DD`, ≤ 366 days) → `{ month (null for from/to), from, to, workplaces: [{workplace_id, worked_minutes, regular_minutes, overtime_minutes: [{kind ("overtime"|"rest_day"|"rest_day_overtime"), rate_bp, minutes}], gross_agorot, bonus_agorot, weeks: [{week_start, worked_minutes, gross_agorot}], days: [{date, worked_minutes, gross_agorot, night_work, hourly_rate_agorot (int|null)}]}], combined: {worked_minutes, gross_agorot, bonus_agorot, weeks: [{week_start, worked_minutes, gross_agorot}]}, params_version, unverified_params: string[], warnings: [{kind, workplace_id, date | week_start, minutes?}] }`
- Only closed, non-deleted shifts count (the running shift is skipped). Archived workplaces appear only with work or a bonus in the period.
- `gross_agorot` is wages only; `bonus_agorot` is a separate line (gross + bonus = income before travel). Bonuses count for the months lying wholly inside the period (with `?month=` exactly that month), so a week view shows `0` and adjacent ranges never count a bonus twice. Weeks start on Sunday. Warning kinds: `missing_rate`, `day_over_legal_maximum`, `weekly_overtime_over_legal_maximum`, `overlapping_shifts`, `rest_day_overtime_rate_unverified`.

## Net-income estimate (T3.2–T3.4) — computed by crates/rules
Every figure is an **estimate** (הערכה), never tax advice. Field names follow `shift_rules` (`MonthEstimate`, `WorkplaceLines`, `ContributionLine`, `IncomeTaxEstimate`, `AnnualLiabilityEstimate`); every amount is integer agorot even without the `_agorot` suffix; credit points are hundredths.
- `GET /api/estimate?month=YYYY-MM` → `{ month, tax_year, credit_points_hundredths (int|null), missing_inputs: string[], inputs: WorkplaceMonth[], combined_estimate (MonthEstimate|null), per_employer_estimate (MonthEstimate|null), per_employer_setup ({main_workplace_id, secondary: "max_rate"}|null), params_version, unverified_params }`
  - `inputs` (what the models receive), one per workplace that had hours, a bonus or a work day in the month (Inference: no travel for a month without work; archived workplaces follow the same rule), in id order: `{workplace_id, hours_gross (the month's gross from /api/totals' engine path), bonuses, travel_amount (travel-history entry in force on the month's last day; 0 while travel_enabled is off), work_days (engine work days with worked minutes; a night shift counts on its start date; used for the travel cap only), deduct: {national_insurance, health_tax} (ni_enabled / health_enabled)}`.
  - `combined_estimate` is the main estimate (D5: tax and contributions once on the total, split back by share).
  - `per_employer_estimate` is the comparison view, only when a workplace has `main_employer: true`; the others are secondary employers **without tax coordination** (`max_rate`; no coordination flag is stored). If the main employer had no work that month it is still included with zero pay.
  - **Credit points missing**: when `tax_profile` has no row for the month's year, no tax figure is produced (no guessed point count): `combined_estimate` and `per_employer_estimate` are null, `missing_inputs` = `["credit_points"]`, `inputs` are still returned. `0` points is an entered value and gives an estimate.
  - `unverified_params`: union of the hours engine's and the estimate's parameter paths whose entry is not `verified` (UI banner).
- `GET /api/estimate/year?year=YYYY` → `{ year, credit_points_hundredths, missing_inputs, months: [{month, gross, taxable_income, income_tax, national_insurance, health_tax, total_deductions, net}], annual_estimate: AnnualLiabilityEstimate|null, params_version, unverified_params }`
  - Months January to December, or to the current month (Asia/Jerusalem) for the current year; each month as the combined estimate. `annual_estimate` = `{months, liability: IncomeTaxEstimate (annual brackets, credits once), withheld (sum of months' income_tax), difference (liability − withheld; > 0 balance due, < 0 refund), outcome ("expected_refund"|"balance_due"|"even"), unverified_params}`.
  - Without credit points for the year: `months: []`, `annual_estimate: null`, `missing_inputs: ["credit_points"]`.
- 422 `invalid_query` (missing or malformed `month`/`year`, before 2000, or a year after the current one); 422 `params_not_available` when no tax parameter is in force for the period.

## Day marks (T4.1, owner scope 2026-12-17)
Vacation and sick days are only marks on the calendar: no effect on pay, no balance or accrual is kept (the leave ledger was dropped).
`DayMark = { id, date, workplace_id (int|null; null = not tied to a workplace), kind ("vacation"|"sick"), note (string|null) }`
- `GET /api/day-marks?month=YYYY-MM` (or `?from=YYYY-MM-DD&to=YYYY-MM-DD`, ≤ 366 days) → `DayMark[]` (not deleted), by date, workplace, id. 422 `invalid_query`.
- `POST /api/day-marks` `{date, kind, workplace_id?, note?}` → 201 `DayMark`. At most one live mark per (date, workplace or none, kind): posting one that exists updates its note and returns 200 with the same id (replay-safe).
- `PUT /api/day-marks/{id}` (same body) → 200 `DayMark`; full replace, idempotent. 404 `day_mark_not_found` (unknown or deleted); 409 `day_mark_exists` when another live mark has the new date, workplace and kind.
- `DELETE /api/day-marks/{id}` → 204 (soft delete, idempotent); 404 `day_mark_not_found` for an id that never existed.
- 422 codes: `invalid_date`, `unknown_workplace`, `invalid_note` (> 2000 chars; blank becomes null), `invalid_body` (also an unknown `kind`).

## Monthly PDF (T4.3, owner scope 2026-12-17)
- `GET /api/months/{YYYY-MM}/pdf` → `application/pdf`, `Content-Disposition: attachment; filename="shifts-YYYY-MM.pdf"`, `Cache-Control: no-store`. Built from **live** data (there is no monthly close or snapshot): closed shifts starting in the month (date, weekday, workplace, start, end with `+1` past midnight, break, hours), per workplace hours, wages, bonuses, travel and gross (same path as `/api/estimate`), the combined net estimate (D5 combined model) with every deduction labelled הערכה, and the month's day marks. Without credit points for the year the net section says none was entered. An empty month still renders. 422 `invalid_month`.
- Typst in-process (ADR-0005): one template (`crates/api/assets/month_report.typ`), one data file, four embedded OFL Noto fonts; no disk, network or clock, so the same data gives the same bytes. User text is data, never markup.

## Export and import (T4.5, owner scope 2026-12-17)
The session cookie is enough (D14; no password re-prompt, overriding plan.md).
- `GET /api/export?format=json|csv` (default json) → the whole data set as an attachment `shift-tracker-export-YYYY-MM-DD.json|csv` (today, Asia/Jerusalem). Tables: workplace, rate_history, pay_rule, travel_history, leave_entitlement, shift, leave_entry, bonus, payslip_actual, tax_profile, day_mark, tax_parameters, month_snapshot. Not exported: user, session, audit_log, month_snapshot_pdf.
  - JSON: `{format: "shift-tracker-export", schema_version (last migration), exported_at, tables: {name: [row]}}`; a row maps every column to its stored integer, string or null (instants in unix seconds, money in agorot, as in the database); ids are kept. 422 `invalid_query` for another format.
  - CSV: one file, one section per table: the table name on its own line, the header row, the rows, an empty line. RFC 4180 quoting, CRLF; text starting with `=`, `+`, `-` or `@` is prefixed with `'` (spreadsheet formula guard).
- `POST /api/import` (a JSON export, up to 16 MiB) → 200 `{imported: {table: count}}`. Only into an empty database (every exported table empty; create the login user first with the CLI): else 409 `database_not_empty`. One transaction; a wrong `format` or `schema_version`, an unknown table or column, a non-integer number or any database constraint failure is 422 `invalid_import` and writes nothing. Export → import into a fresh database → export gives the identical file (tested).

## Calendar helpers
- The Hebrew date is computed in the browser (`Intl` with `calendar: 'hebrew'`).
- `GET /api/holidays?year=YYYY` (or `?from&to`) → `[{date, key, name_he, kind}]`, `kind` = `rest_day` | `eve` | `chol_hamoed` | `observance`; `key` is a stable id (e.g. `yom_haatzmaut`) for he.json. Static table in crates/api for 2026–2027; other years return `[]`.
