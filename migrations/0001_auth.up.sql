-- T1.2 · Authentication tables (D6, ADR-0003).
-- No recovery_email column and no recovery_token table: D6 (recovery by one-time offline phrase only).
-- Every table is STRICT so a column accepts only its declared type (invariants 1 and 2).
-- Instants are INTEGER unix seconds in UTC (invariant 2).

-- Single user: the CHECK on id allows exactly one row.
CREATE TABLE user (
    id                   INTEGER PRIMARY KEY CHECK (id = 1),
    username             TEXT    NOT NULL UNIQUE
                         CHECK (length(username) BETWEEN 1 AND 64 AND username = trim(username)),
    -- PHC string; the GLOB refuses anything that is not an Argon2id hash (never a readable password).
    password_hash        TEXT    NOT NULL CHECK (password_hash GLOB '$argon2id$*'),
    -- NULL until the phrase is first generated at set-up; Argon2id like the password.
    recovery_phrase_hash TEXT    CHECK (recovery_phrase_hash IS NULL OR recovery_phrase_hash GLOB '$argon2id$*'),
    password_changed_at  INTEGER NOT NULL CHECK (password_changed_at >= 0),
    created_at           INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at           INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at)
) STRICT;

-- Server-side sessions. Only SHA-256(token) is stored (32 bytes); the token itself never is.
-- Idle and absolute timeouts per ADR-0003; the durations themselves are configuration (T1.3).
CREATE TABLE session (
    id               INTEGER PRIMARY KEY,
    user_id          INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    token_hash       BLOB    NOT NULL UNIQUE CHECK (length(token_hash) = 32),
    created_at       INTEGER NOT NULL CHECK (created_at >= 0),
    last_seen        INTEGER NOT NULL CHECK (last_seen >= created_at),
    -- Absolute expiry: fixed at creation, never extended.
    expires_at       INTEGER NOT NULL CHECK (expires_at > created_at),
    -- Idle expiry: moved forward on activity, never past the absolute expiry.
    idle_expires_at  INTEGER NOT NULL CHECK (idle_expires_at > last_seen AND idle_expires_at <= expires_at)
) STRICT;

CREATE INDEX session_user ON session (user_id);
CREATE INDEX session_expires ON session (expires_at);
