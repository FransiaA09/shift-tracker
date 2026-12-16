-- T1.2 · Workplaces and their pay set-up (D7, D12).
-- Money is INTEGER agorot (suffix _agorot); durations are INTEGER minutes (suffix _minutes);
-- percentages are INTEGER basis points (suffix _bp, 12500 = 125 %); fractional days are
-- INTEGER hundredths (suffix _hundredths, 150 = 1.5 days). No REAL column exists (invariant 1).
-- No legal rate, threshold or default amount appears here (rule 3): those live in crates/rules/params.

CREATE TABLE workplace (
    id                                  INTEGER PRIMARY KEY,
    name                                TEXT    NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 100),
    colour                              TEXT    NOT NULL
                                        CHECK (colour GLOB '#[0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f][0-9A-Fa-f]'),
    -- D7: shift_based (24/7, night shifts, five- or six-day week) or day_five_day (day shifts, five-day week).
    schedule_type                       TEXT    NOT NULL CHECK (schedule_type IN ('shift_based', 'day_five_day')),
    week_days                           INTEGER NOT NULL CHECK (week_days IN (5, 6)),
    -- D12: per-workplace daily standard. NULL means "use the default from crates/rules/params"
    -- (six_day_week_default_day_standard), so no legal value is copied into the schema.
    daily_standard_minutes              INTEGER CHECK (daily_standard_minutes IS NULL OR daily_standard_minutes BETWEEN 1 AND 1440),
    daily_standard_before_rest_minutes  INTEGER CHECK (daily_standard_before_rest_minutes IS NULL OR daily_standard_before_rest_minutes BETWEEN 1 AND 1440),
    -- Seniority start (local calendar date, YYYY-MM-DD).
    start_date                          TEXT    NOT NULL CHECK (date(start_date) IS start_date),
    ni_enabled                          INTEGER NOT NULL CHECK (ni_enabled IN (0, 1)),
    health_enabled                      INTEGER NOT NULL CHECK (health_enabled IN (0, 1)),
    travel_enabled                      INTEGER NOT NULL CHECK (travel_enabled IN (0, 1)),
    travel_monthly_amount_agorot        INTEGER NOT NULL DEFAULT 0 CHECK (travel_monthly_amount_agorot >= 0),
    -- D12: shift-work tax credit is off unless the owner enables it.
    shift_work_credit_enabled           INTEGER NOT NULL DEFAULT 0 CHECK (shift_work_credit_enabled IN (0, 1)),
    created_at                          INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at                          INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at),
    archived_at                         INTEGER CHECK (archived_at IS NULL OR archived_at >= created_at),
    -- D7: day_five_day always has a five-day week.
    CHECK (schedule_type <> 'day_five_day' OR week_days = 5)
) STRICT;

-- Hourly pay with effective-from dates; back-filled months use the rate in force that day.
CREATE TABLE rate_history (
    id                   INTEGER PRIMARY KEY,
    workplace_id         INTEGER NOT NULL REFERENCES workplace (id),
    effective_from       TEXT    NOT NULL CHECK (date(effective_from) IS effective_from),
    hourly_rate_agorot   INTEGER NOT NULL CHECK (hourly_rate_agorot > 0),
    created_at           INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    UNIQUE (workplace_id, effective_from)
) STRICT;

-- Editable overtime tiers and premiums. after_minutes is the tier start (NULL for kinds without one).
CREATE TABLE pay_rule (
    id             INTEGER PRIMARY KEY,
    workplace_id   INTEGER NOT NULL REFERENCES workplace (id),
    kind           TEXT    NOT NULL
                   CHECK (kind IN ('daily_overtime', 'weekly_overtime', 'rest_day', 'night', 'holiday')),
    after_minutes  INTEGER CHECK (after_minutes IS NULL OR after_minutes >= 0),
    percent_bp     INTEGER NOT NULL CHECK (percent_bp >= 0),
    sort_order     INTEGER NOT NULL CHECK (sort_order >= 0),
    created_at     INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at     INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at),
    UNIQUE (workplace_id, kind, sort_order)
) STRICT;

-- Leave entitlement per seniority year (D12 C6: the law's table, converted per week type,
-- editable per workplace). Rows are written by the API from crates/rules/params, never seeded here.
CREATE TABLE leave_entitlement (
    id                              INTEGER PRIMARY KEY,
    workplace_id                    INTEGER NOT NULL REFERENCES workplace (id),
    seniority_year                  INTEGER NOT NULL CHECK (seniority_year >= 1),
    vacation_days_hundredths        INTEGER NOT NULL CHECK (vacation_days_hundredths >= 0),
    sick_accrual_hundredths_month   INTEGER NOT NULL CHECK (sick_accrual_hundredths_month >= 0),
    sick_cap_days_hundredths        INTEGER NOT NULL CHECK (sick_cap_days_hundredths >= 0),
    source                          TEXT    NOT NULL CHECK (source IN ('law', 'contract')),
    created_at                      INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at                      INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at),
    UNIQUE (workplace_id, seniority_year)
) STRICT;
