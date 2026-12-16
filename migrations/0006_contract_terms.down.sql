-- Reverses 0006: rest_overtime rules are dropped (the old kind CHECK does not allow them).
ALTER TABLE pay_rule RENAME TO pay_rule_0006_new;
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
INSERT INTO pay_rule (id, workplace_id, kind, after_minutes, percent_bp, sort_order, created_at, updated_at)
    SELECT id, workplace_id, kind, after_minutes, percent_bp, sort_order, created_at, updated_at
    FROM pay_rule_0006_new WHERE kind <> 'rest_overtime';
DROP TABLE pay_rule_0006_new;

ALTER TABLE workplace DROP COLUMN ignore_night_day_standard;
ALTER TABLE workplace DROP COLUMN weekly_counts_all_hours;
ALTER TABLE workplace DROP COLUMN rest_window_end_minute;
ALTER TABLE workplace DROP COLUMN rest_window_end_day;
ALTER TABLE workplace DROP COLUMN rest_window_start_minute;
ALTER TABLE workplace DROP COLUMN rest_window_start_day;
