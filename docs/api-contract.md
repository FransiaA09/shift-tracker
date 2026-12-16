# API contract (Release 1)

All JSON. Money in integer agorot, durations in integer minutes, instants as ISO-8601 UTC strings (`2026-12-16T06:00:00Z`), dates `YYYY-MM-DD`, months `YYYY-MM`. All routes except `/api/health` and `/api/auth/login|recover` need the session cookie (401 otherwise). Errors: `{ "error": "<code>", "message": "<english>" }`; the web app maps codes to Hebrew.

## Auth (T1.3)
- `POST /api/auth/login` `{username, password}` → 204 + cookie
- `POST /api/auth/logout` → 204 · `POST /api/auth/logout-all` → 204
- `GET /api/auth/me` → `{username}`
- `POST /api/auth/change-password` `{current_password, new_password}` → 204
- `POST /api/auth/recover` `{username, recovery_phrase, new_password}` → `{new_recovery_phrase}`

## Common
- Instants: send `YYYY-MM-DDTHH:MM:SSZ` (an offset such as `+02:00` and milliseconds are also accepted; sub-seconds are dropped). Responses always use `YYYY-MM-DDTHH:MM:SSZ`.
- `*_bp` is basis points everywhere: `12500` = 125 %.
- Status codes: 400/422 invalid input (`invalid_body` for wrong JSON/unknown fields, otherwise a specific code), 401 `unauthenticated`, 404 `*_not_found`, 409 `open_shift_exists`, 410 `shift_deleted`, 415 non-JSON body, 429 `too_many_attempts`.

## Workplaces (T2.1)
`Workplace = { id, name, colour (#rrggbb, lowercased), schedule_type ("shift_based"|"day_five_day"), week_days (5|6; 5 for day_five_day), start_date, daily_standard_minutes (int|null), daily_standard_before_rest_minutes (int|null), rest_window (RestWindow|null), weekly_counts_all_hours (bool), night_day_standard_minutes (int|null), travel_enabled, travel_monthly_agorot, ni_enabled, health_enabled, archived (bool), current_rate_agorot (int|null), below_minimum_wage (bool), pay_rules: PayRule[] }`
- Contract terms (owner decision 2026-12-16; engine fields of `shift_rules::PayOverrides` / `WorkplaceRules`): `daily_standard_before_rest_minutes` = six-day week, the day before the rest day (null = law, 7 h). `RestWindow = { start_day, start_minute, end_day, end_minute }`, days 0 = Sunday … 6 = Saturday, minutes 0..1439, local time, end exclusive, may wrap past Saturday (e.g. Friday 16:00 → Sunday 04:00 = `{5, 960, 0, 240}`); null = the whole Saturday. `weekly_counts_all_hours`: every worked hour counts towards the weekly standard and past it every hour is overtime (default false = law). `night_day_standard_minutes`: regular minutes of a night shift before overtime starts, per workplace (owner, 2026-12-16); null = the law (7 h). All four are optional in POST/PUT bodies; absent on PUT = keep.
- `current_rate_agorot` is the rate in force today (Asia/Jerusalem); future-dated rates are ignored. `below_minimum_wage` compares it with the minimum hourly wage in force today (from crates/rules/params); false when there is no current rate.
- `PayRule = { kind ("daily_overtime"|"weekly_overtime"|"rest_day"|"rest_overtime"|"night"|"holiday"), after_minutes (int|null), percent_bp }`. `rest_overtime`: tiers for overtime inside the rest window, same shape as `daily_overtime` (e.g. 17500 from 0, 20000 from 120); absent = max(tier, rest rate), flagged unverified. Kinds not listed use the law's defaults. `daily_overtime`: tiers in order; `after_minutes` = overtime minutes into the day where the tier starts (first 0, strictly increasing); `percent_bp` = the tier's rate. `weekly_overtime` (≤1): `after_minutes` = weekly standard. `rest_day` (≤1): rate in the weekly rest. `night` (≤1): premium added in the night window. `holiday` (≤1): stored, not used yet. `after_minutes` must be null for non-overtime kinds.
- `GET /api/workplaces` → `Workplace[]` (archived included, flagged)
- `POST /api/workplaces` `{name, colour, schedule_type, week_days, start_date, daily_standard_minutes?, daily_standard_before_rest_minutes?, rest_window?, weekly_counts_all_hours?, night_day_standard_minutes?, travel_enabled, travel_monthly_agorot?, ni_enabled, health_enabled, pay_rules?}` → 201 `Workplace`
- `PUT /api/workplaces/{id}` (same body) → `Workplace`. `pay_rules` absent = keep; present = replace all.
- `POST /api/workplaces/{id}/archive` → 204 · `POST /api/workplaces/{id}/unarchive` → 204 (both idempotent)
- `GET /api/workplaces/{id}/rates` → `[{effective_from, hourly_rate_agorot, below_minimum_wage}]` oldest first (`below_minimum_wage` here is against the minimum in force on `effective_from`)
- `POST /api/workplaces/{id}/rates` `{effective_from, hourly_rate_agorot}` → 201 `Workplace`. Posting an existing date replaces its rate (idempotent).
- `PATCH /api/workplaces/{id}/rates/{effective_from}` `{hourly_rate_agorot}` → 200 `Workplace`, 404 `rate_not_found`
- `DELETE /api/workplaces/{id}/rates/{effective_from}` → 204, 404 `rate_not_found`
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

## Totals (T2.6) — computed by crates/rules
- `GET /api/totals?month=YYYY-MM` (or `?from=YYYY-MM-DD&to=YYYY-MM-DD`, ≤ 366 days) → `{ month (null for from/to), from, to, workplaces: [{workplace_id, worked_minutes, regular_minutes, overtime_minutes: [{kind ("overtime"|"rest_day"|"rest_day_overtime"), rate_bp, minutes}], gross_agorot, weeks: [{week_start, worked_minutes, gross_agorot}], days: [{date, worked_minutes, gross_agorot, night_work, hourly_rate_agorot (int|null)}]}], combined: {worked_minutes, gross_agorot, weeks: [{week_start, worked_minutes, gross_agorot}]}, params_version, unverified_params: string[], warnings: [{kind, workplace_id, date | week_start, minutes?}] }`
- Only closed, non-deleted shifts count (the running shift is skipped). Archived workplaces appear only with work in the period. Weeks start on Sunday. Warning kinds: `missing_rate`, `day_over_legal_maximum`, `weekly_overtime_over_legal_maximum`, `overlapping_shifts`, `rest_day_overtime_rate_unverified`.

## Calendar helpers
- The Hebrew date is computed in the browser (`Intl` with `calendar: 'hebrew'`).
- `GET /api/holidays?year=YYYY` (or `?from&to`) → `[{date, key, name_he, kind}]`, `kind` = `rest_day` | `eve` | `chol_hamoed` | `observance`; `key` is a stable id (e.g. `yom_haatzmaut`) for he.json. Static table in crates/api for 2026–2027; other years return `[]`.
