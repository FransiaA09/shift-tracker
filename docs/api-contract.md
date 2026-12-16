# API contract (Release 1)

All JSON. Money in integer agorot, durations in integer minutes, instants as ISO-8601 UTC strings (`2026-12-16T06:00:00Z`), dates `YYYY-MM-DD`, months `YYYY-MM`. All routes except `/api/health` and `/api/auth/login|recover` need the session cookie (401 otherwise). Errors: `{ "error": "<code>", "message": "<english>" }`; the web app maps codes to Hebrew.

## Auth (T1.3)
- `POST /api/auth/login` `{username, password}` → 204 + cookie
- `POST /api/auth/logout` → 204 · `POST /api/auth/logout-all` → 204
- `GET /api/auth/me` → `{username}`
- `POST /api/auth/change-password` `{current_password, new_password}` → 204
- `POST /api/auth/recover` `{username, recovery_phrase, new_password}` → `{new_recovery_phrase}`

## Workplaces (T2.1)
`Workplace = { id, name, colour (#rrggbb), schedule_type ("shift_based"|"day_five_day"), week_days (5|6), start_date, daily_standard_minutes (int|null), travel_enabled, travel_monthly_agorot, ni_enabled, health_enabled, archived (bool), current_rate_agorot (int|null) }`
- `GET /api/workplaces` → `Workplace[]` (archived included, flagged)
- `POST /api/workplaces` (Workplace without id/archived/current_rate) → `Workplace`
- `PUT /api/workplaces/{id}` → `Workplace` · `POST /api/workplaces/{id}/archive` → 204
- `GET /api/workplaces/{id}/rates` → `[{effective_from, hourly_rate_agorot}]`
- `POST /api/workplaces/{id}/rates` `{effective_from, hourly_rate_agorot}` → 201
- Response header-free warning: `Workplace.below_minimum_wage: bool` (server computes from params)

## Shifts (T2.3, T2.4, T2.5)
`Shift = { id (client UUID v4, lowercase), workplace_id, start_utc, end_utc (null while running), break_minutes, source ("clock"|"manual"), note (string|null), updated_at }`
- `PUT /api/shifts/{id}` (full Shift minus updated_at) → `Shift` — **idempotent upsert**; the offline queue replays it safely. 409 `{error:"open_shift_exists", open_shift_id}` if it would create a second open shift.
- `DELETE /api/shifts/{id}` → 204 (soft delete; idempotent)
- `GET /api/shifts?from=YYYY-MM-DD&to=YYYY-MM-DD` → `Shift[]` (Asia/Jerusalem dates, inclusive)
- `GET /api/shifts/open` → `Shift | null`

## Totals (T2.6) — computed by crates/rules
- `GET /api/totals?month=YYYY-MM` → `{ month, workplaces: [{workplace_id, worked_minutes, regular_minutes, overtime_minutes: [{rate_bp, minutes}], gross_agorot, weeks: [{week_start, worked_minutes, gross_agorot}]}], combined: {worked_minutes, gross_agorot}, params_version, unverified_params: string[] }`

## Calendar helpers
- Holidays and the Hebrew date are computed in the browser (`Intl` with `calendar: 'hebrew'`); the holiday list comes from `GET /api/holidays?year=YYYY` → `[{date, name_he, kind}]` (T2.5, may start as a static table in crates/rules/params).
