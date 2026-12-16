-- T1.2 · Append-only audit log of every mutation.
-- Never holds a password, recovery phrase or token: the API writes only entity snapshots without
-- secret columns, and authentication failures without the submitted value (ADR-0003).
CREATE TABLE audit_log (
    id           INTEGER PRIMARY KEY,
    at_utc       INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (at_utc >= 0),
    entity       TEXT    NOT NULL CHECK (length(entity) BETWEEN 1 AND 64),
    entity_id    TEXT    CHECK (entity_id IS NULL OR length(entity_id) BETWEEN 1 AND 64),
    action       TEXT    NOT NULL CHECK (length(action) BETWEEN 1 AND 64),
    before_json  TEXT    CHECK (before_json IS NULL OR json_valid(before_json)),
    after_json   TEXT    CHECK (after_json IS NULL OR json_valid(after_json))
) STRICT;

CREATE INDEX audit_log_at ON audit_log (at_utc);
CREATE INDEX audit_log_entity ON audit_log (entity, entity_id);

CREATE TRIGGER audit_log_no_update
BEFORE UPDATE ON audit_log
BEGIN
    SELECT RAISE(ABORT, 'audit_log is append-only');
END;

CREATE TRIGGER audit_log_no_delete
BEFORE DELETE ON audit_log
BEGIN
    SELECT RAISE(ABORT, 'audit_log is append-only');
END;
