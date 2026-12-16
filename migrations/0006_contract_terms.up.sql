-- Contract pay terms per workplace (owner decision 2026-12-16; engine fields of
-- shift_rules::WorkplaceRules.rest_window and PayOverrides). No legal value appears here (rule 3).
--
-- Rest window: local weekday (0 = Sunday .. 6 = Saturday) and minute of day (0..1439), end
-- exclusive, may wrap past Saturday. All four columns NULL (the whole Saturday) or all set.
-- The cross-column CHECK sits on the last column so the down migration can drop the columns
-- in reverse order.
ALTER TABLE workplace ADD COLUMN rest_window_start_day INTEGER
    CHECK (rest_window_start_day IS NULL OR rest_window_start_day BETWEEN 0 AND 6);
ALTER TABLE workplace ADD COLUMN rest_window_start_minute INTEGER
    CHECK (rest_window_start_minute IS NULL OR rest_window_start_minute BETWEEN 0 AND 1439);
ALTER TABLE workplace ADD COLUMN rest_window_end_day INTEGER
    CHECK (rest_window_end_day IS NULL OR rest_window_end_day BETWEEN 0 AND 6);
ALTER TABLE workplace ADD COLUMN rest_window_end_minute INTEGER
    CHECK (rest_window_end_minute IS NULL OR rest_window_end_minute BETWEEN 0 AND 1439)
    CHECK (
        (rest_window_start_day IS NULL AND rest_window_start_minute IS NULL
            AND rest_window_end_day IS NULL AND rest_window_end_minute IS NULL)
        OR (rest_window_start_day IS NOT NULL AND rest_window_start_minute IS NOT NULL
            AND rest_window_end_day IS NOT NULL AND rest_window_end_minute IS NOT NULL
            AND (rest_window_start_day <> rest_window_end_day
                 OR rest_window_start_minute <> rest_window_end_minute))
    );
-- Every worked hour counts towards the weekly standard (0 = the law's model).
ALTER TABLE workplace ADD COLUMN weekly_counts_all_hours INTEGER NOT NULL DEFAULT 0
    CHECK (weekly_counts_all_hours IN (0, 1));
-- Night days use the ordinary day standard (0 = the law's night standard).
ALTER TABLE workplace ADD COLUMN ignore_night_day_standard INTEGER NOT NULL DEFAULT 0
    CHECK (ignore_night_day_standard IN (0, 1));

-- pay_rule gains the kind 'rest_overtime' (overtime tiers inside the rest window).
-- Rebuilt by renaming the old table away so the new one keeps an unquoted CREATE statement.
ALTER TABLE pay_rule RENAME TO pay_rule_0006_old;
CREATE TABLE pay_rule (
    id             INTEGER PRIMARY KEY,
    workplace_id   INTEGER NOT NULL REFERENCES workplace (id),
    kind           TEXT    NOT NULL
                   CHECK (kind IN ('daily_overtime', 'weekly_overtime', 'rest_day', 'rest_overtime', 'night', 'holiday')),
    after_minutes  INTEGER CHECK (after_minutes IS NULL OR after_minutes >= 0),
    percent_bp     INTEGER NOT NULL CHECK (percent_bp >= 0),
    sort_order     INTEGER NOT NULL CHECK (sort_order >= 0),
    created_at     INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at     INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at),
    UNIQUE (workplace_id, kind, sort_order)
) STRICT;
INSERT INTO pay_rule (id, workplace_id, kind, after_minutes, percent_bp, sort_order, created_at, updated_at)
    SELECT id, workplace_id, kind, after_minutes, percent_bp, sort_order, created_at, updated_at
    FROM pay_rule_0006_old;
DROP TABLE pay_rule_0006_old;
