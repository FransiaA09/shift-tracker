-- T1.2 · Day-to-day records: shifts, leave, bonuses, payslip figures.

-- The core record. id is a lowercase UUID generated on the device, so a retried sync is idempotent.
-- start_utc / end_utc are UTC instants in unix seconds (invariant 2); time_zone is the display zone.
-- Soft-deleted (deleted_at), never erased.
CREATE TABLE shift (
    id                      TEXT    PRIMARY KEY NOT NULL
                            CHECK (id GLOB '[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]-[0-9a-f][0-9a-f][0-9a-f][0-9a-f]-[0-9a-f][0-9a-f][0-9a-f][0-9a-f]-[0-9a-f][0-9a-f][0-9a-f][0-9a-f]-[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]'),
    workplace_id            INTEGER NOT NULL REFERENCES workplace (id),
    start_utc               INTEGER NOT NULL CHECK (start_utc >= 0),
    -- NULL while the shift is running.
    end_utc                 INTEGER CHECK (end_utc IS NULL OR end_utc > start_utc),
    time_zone               TEXT    NOT NULL DEFAULT 'Asia/Jerusalem' CHECK (length(time_zone) BETWEEN 1 AND 64),
    break_minutes           INTEGER NOT NULL DEFAULT 0 CHECK (break_minutes >= 0),
    source                  TEXT    NOT NULL CHECK (source IN ('clock', 'manual')),
    -- Per-shift pay adjustment in basis points (0 = none); never below -100 %.
    pay_adjustment_bp       INTEGER NOT NULL DEFAULT 0 CHECK (pay_adjustment_bp >= -10000),
    note                    TEXT    CHECK (note IS NULL OR length(note) <= 2000),
    created_at              INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at              INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at),
    deleted_at              INTEGER CHECK (deleted_at IS NULL OR deleted_at >= created_at),
    -- A break cannot be longer than the shift.
    CHECK (end_utc IS NULL OR break_minutes * 60 <= end_utc - start_utc)
) STRICT;

-- Invariant 4: at most one open shift. The app has exactly one user (user.id = 1), so
-- "per user" is the whole table. The indexed expression is the constant 1 for every row in
-- the partial index, so a second open, non-deleted shift violates uniqueness.
-- (A plain UNIQUE on end_utc would not work: SQLite treats NULLs as distinct.)
CREATE UNIQUE INDEX shift_one_open ON shift ((end_utc IS NULL))
    WHERE end_utc IS NULL AND deleted_at IS NULL;

CREATE INDEX shift_workplace_start ON shift (workplace_id, start_utc);
CREATE INDEX shift_start ON shift (start_utc);

-- Free and sick days taken. day_fraction_hundredths: 100 = a full day, 50 = half a day.
CREATE TABLE leave_entry (
    id                       INTEGER PRIMARY KEY,
    workplace_id             INTEGER NOT NULL REFERENCES workplace (id),
    date                     TEXT    NOT NULL CHECK (date(date) IS date),
    type                     TEXT    NOT NULL CHECK (type IN ('vacation', 'sick', 'holiday', 'other')),
    day_fraction_hundredths  INTEGER NOT NULL CHECK (day_fraction_hundredths BETWEEN 1 AND 100),
    note                     TEXT    CHECK (note IS NULL OR length(note) <= 2000),
    created_at               INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at               INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at),
    deleted_at               INTEGER CHECK (deleted_at IS NULL OR deleted_at >= created_at)
) STRICT;

CREATE UNIQUE INDEX leave_entry_one_per_day ON leave_entry (workplace_id, date, type)
    WHERE deleted_at IS NULL;

-- One-off bonuses counted in that month's income (D4). month is YYYY-MM.
CREATE TABLE bonus (
    id             INTEGER PRIMARY KEY,
    workplace_id   INTEGER NOT NULL REFERENCES workplace (id),
    month          TEXT    NOT NULL
                   CHECK (month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND date(month || '-01') IS month || '-01'),
    paid_on        TEXT    CHECK (paid_on IS NULL OR (date(paid_on) IS paid_on AND substr(paid_on, 1, 7) = month)),
    amount_agorot  INTEGER NOT NULL CHECK (amount_agorot > 0),
    note           TEXT    CHECK (note IS NULL OR length(note) <= 2000),
    created_at     INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at     INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at),
    deleted_at     INTEGER CHECK (deleted_at IS NULL OR deleted_at >= created_at)
) STRICT;

CREATE INDEX bonus_workplace_month ON bonus (workplace_id, month);

-- Real payslip figures for calibration (T3.5). Lines a payslip does not show stay NULL.
CREATE TABLE payslip_actual (
    id                  INTEGER PRIMARY KEY,
    workplace_id        INTEGER NOT NULL REFERENCES workplace (id),
    month               TEXT    NOT NULL
                        CHECK (month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND date(month || '-01') IS month || '-01'),
    gross_agorot        INTEGER NOT NULL CHECK (gross_agorot >= 0),
    net_agorot          INTEGER NOT NULL,
    income_tax_agorot   INTEGER CHECK (income_tax_agorot IS NULL OR income_tax_agorot >= 0),
    ni_agorot           INTEGER CHECK (ni_agorot IS NULL OR ni_agorot >= 0),
    health_agorot       INTEGER CHECK (health_agorot IS NULL OR health_agorot >= 0),
    created_at          INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at          INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at),
    UNIQUE (workplace_id, month)
) STRICT;
