ALTER TABLE workplace ADD COLUMN ignore_night_day_standard INTEGER NOT NULL DEFAULT 0
    CHECK (ignore_night_day_standard IN (0, 1));
UPDATE workplace SET ignore_night_day_standard = 1 WHERE night_day_standard_minutes IS NOT NULL;
ALTER TABLE workplace DROP COLUMN night_day_standard_minutes;
