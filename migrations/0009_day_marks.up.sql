-- T4.1 (owner scope, 2026-12-17) · Calendar day marks: a day can be marked as vacation or sick.
-- A mark has no effect on pay and no balance is tracked. workplace_id NULL = not tied to one.
CREATE TABLE day_mark (
    id            INTEGER PRIMARY KEY,
    date          TEXT    NOT NULL CHECK (date(date) IS date),
    workplace_id  INTEGER REFERENCES workplace (id),
    kind          TEXT    NOT NULL CHECK (kind IN ('vacation', 'sick')),
    note          TEXT    CHECK (note IS NULL OR length(note) <= 2000),
    created_at    INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at    INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at),
    deleted_at    INTEGER CHECK (deleted_at IS NULL OR deleted_at >= created_at)
) STRICT;

-- One live mark per (date, workplace or none, kind): a replayed POST finds the same row.
CREATE UNIQUE INDEX day_mark_one_per_day ON day_mark (date, ifnull(workplace_id, 0), kind)
    WHERE deleted_at IS NULL;
