-- T3.2 · Stored inputs of the net-income estimate (the engine is wired by a later task).
-- Money is INTEGER agorot. No legal rate, threshold or cap appears here (rule 3).

-- Fixed monthly travel amount per workplace, with effective-from dates (like rate_history).
-- The amount for a month is the row in force on the month's last day. It is paid only while
-- workplace.travel_enabled = 1. workplace.travel_monthly_amount_agorot is kept for
-- compatibility; this table is the source of truth.
CREATE TABLE travel_history (
    id                      INTEGER PRIMARY KEY,
    workplace_id            INTEGER NOT NULL REFERENCES workplace (id),
    effective_from          TEXT    NOT NULL CHECK (date(effective_from) IS effective_from),
    monthly_amount_agorot   INTEGER NOT NULL CHECK (monthly_amount_agorot >= 0),
    created_at              INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    UNIQUE (workplace_id, effective_from)
) STRICT;

INSERT INTO travel_history (workplace_id, effective_from, monthly_amount_agorot, created_at)
    SELECT id, start_date, travel_monthly_amount_agorot, created_at
    FROM workplace WHERE travel_monthly_amount_agorot > 0;

-- The main employer (form 101): where the credit points are claimed. Used by the per-employer
-- comparison model (D5); the combined estimate does not depend on it. At most one workplace.
ALTER TABLE workplace ADD COLUMN tax_main_employer INTEGER NOT NULL DEFAULT 0
    CHECK (tax_main_employer IN (0, 1));
CREATE UNIQUE INDEX workplace_one_main_employer ON workplace (tax_main_employer)
    WHERE tax_main_employer = 1;
