-- Night-shift overtime threshold per workplace (owner, 2026-12-16): regular minutes of a
-- night work day before overtime; NULL = the law (7 h). Replaces the 0006 on/off flag.
ALTER TABLE workplace ADD COLUMN night_day_standard_minutes INTEGER
    CHECK (night_day_standard_minutes IS NULL OR night_day_standard_minutes BETWEEN 1 AND 1440);
UPDATE workplace SET night_day_standard_minutes = coalesce(daily_standard_minutes, 480)
    WHERE ignore_night_day_standard = 1;
ALTER TABLE workplace DROP COLUMN ignore_night_day_standard;
