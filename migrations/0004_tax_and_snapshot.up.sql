-- T1.2 · Tax profile, versioned law parameters and the frozen monthly snapshot (invariant 3).

-- The owner's credit points per tax year, in hundredths (225 = 2.25 points).
CREATE TABLE tax_profile (
    id                        INTEGER PRIMARY KEY,
    tax_year                  INTEGER NOT NULL UNIQUE CHECK (tax_year BETWEEN 2000 AND 2100),
    credit_points_hundredths  INTEGER NOT NULL CHECK (credit_points_hundredths >= 0),
    created_at                INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0),
    updated_at                INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (updated_at >= created_at)
) STRICT;

-- Versioned law. The JSON is loaded by the API from crates/rules/params/<year>.json; nothing is
-- seeded here (rule 3). A version is never rewritten: a change is a new (year, version) row.
CREATE TABLE tax_parameters (
    id                 INTEGER PRIMARY KEY,
    year               INTEGER NOT NULL CHECK (year BETWEEN 2000 AND 2100),
    version            TEXT    NOT NULL CHECK (length(version) BETWEEN 1 AND 32),
    effective_from     TEXT    NOT NULL CHECK (date(effective_from) IS effective_from),
    params_json        TEXT    NOT NULL CHECK (json_valid(params_json) AND json_type(params_json) = 'object'),
    source_urls_json   TEXT    NOT NULL CHECK (json_valid(source_urls_json) AND json_type(source_urls_json) = 'array'),
    -- NULL while any parameter in the version is still unverified.
    verified_at        TEXT    CHECK (verified_at IS NULL OR date(verified_at) IS verified_at),
    loaded_at          INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (loaded_at >= 0),
    UNIQUE (year, version)
) STRICT;

CREATE TRIGGER tax_parameters_no_update
BEFORE UPDATE ON tax_parameters
BEGIN
    SELECT RAISE(ABORT, 'tax_parameters rows are immutable; insert a new version');
END;

-- Frozen closed month (invariant 3). workplace_id NULL = combined across all workplaces.
-- A row is never updated or deleted; a correction inserts revision n+1 that supersedes revision n.
-- The dashboard reads month_snapshot_current (latest revision per month and workplace).
CREATE TABLE month_snapshot (
    id                   INTEGER PRIMARY KEY,
    month                TEXT    NOT NULL
                         CHECK (month GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]' AND date(month || '-01') IS month || '-01'),
    workplace_id         INTEGER REFERENCES workplace (id),
    revision             INTEGER NOT NULL CHECK (revision >= 1),
    supersedes_id        INTEGER REFERENCES month_snapshot (id),
    revision_reason      TEXT    CHECK (revision_reason IS NULL OR length(revision_reason) BETWEEN 1 AND 2000),
    worked_minutes       INTEGER NOT NULL CHECK (worked_minutes >= 0),
    gross_agorot         INTEGER NOT NULL CHECK (gross_agorot >= 0),
    travel_agorot        INTEGER NOT NULL CHECK (travel_agorot >= 0),
    bonus_agorot         INTEGER NOT NULL CHECK (bonus_agorot >= 0),
    income_tax_agorot    INTEGER NOT NULL CHECK (income_tax_agorot >= 0),
    ni_agorot            INTEGER NOT NULL CHECK (ni_agorot >= 0),
    health_agorot        INTEGER NOT NULL CHECK (health_agorot >= 0),
    net_agorot           INTEGER NOT NULL,
    -- Full line-by-line breakdown returned by crates/rules (integers only).
    detail_json          TEXT    NOT NULL CHECK (json_valid(detail_json)),
    -- The exact law version the figures were computed with.
    tax_parameters_id    INTEGER NOT NULL REFERENCES tax_parameters (id),
    closed_at            INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (closed_at >= 0),
    -- Revision 1 supersedes nothing; every later revision supersedes one row and says why.
    CHECK ((revision = 1 AND supersedes_id IS NULL)
        OR (revision > 1 AND supersedes_id IS NOT NULL AND revision_reason IS NOT NULL))
) STRICT;

-- One row per (month, workplace or combined, revision). NULL workplace_id maps to 0 so the
-- combined snapshot is unique too (ids start at 1).
CREATE UNIQUE INDEX month_snapshot_unique_revision
    ON month_snapshot (month, ifnull(workplace_id, 0), revision);

-- A revision must supersede the immediately preceding revision of the same month and workplace.
CREATE TRIGGER month_snapshot_revision_chain
BEFORE INSERT ON month_snapshot
WHEN NEW.supersedes_id IS NOT NULL AND NEW.revision > 1
BEGIN
    SELECT RAISE(ABORT, 'a revision must supersede the previous revision of the same month and workplace')
    WHERE NOT EXISTS (
        SELECT 1 FROM month_snapshot AS p
        WHERE p.id = NEW.supersedes_id
          AND p.month = NEW.month
          AND p.workplace_id IS NEW.workplace_id
          AND p.revision + 1 = NEW.revision
    );
END;

CREATE TRIGGER month_snapshot_no_update
BEFORE UPDATE ON month_snapshot
BEGIN
    SELECT RAISE(ABORT, 'month_snapshot rows are immutable; insert a revision');
END;

CREATE TRIGGER month_snapshot_no_delete
BEFORE DELETE ON month_snapshot
BEGIN
    SELECT RAISE(ABORT, 'month_snapshot rows are immutable; insert a revision');
END;

-- The PDF rendered from one snapshot row (T4.3). Kept apart so the snapshot row is complete and
-- frozen at insert time; the PDF row is equally immutable once written.
CREATE TABLE month_snapshot_pdf (
    snapshot_id   INTEGER PRIMARY KEY REFERENCES month_snapshot (id),
    pdf_blob      BLOB    NOT NULL CHECK (length(pdf_blob) > 0),
    sha256        BLOB    NOT NULL CHECK (length(sha256) = 32),
    created_at    INTEGER NOT NULL DEFAULT (unixepoch()) CHECK (created_at >= 0)
) STRICT;

CREATE TRIGGER month_snapshot_pdf_no_update
BEFORE UPDATE ON month_snapshot_pdf
BEGIN
    SELECT RAISE(ABORT, 'month_snapshot_pdf rows are immutable');
END;

CREATE TRIGGER month_snapshot_pdf_no_delete
BEFORE DELETE ON month_snapshot_pdf
BEGIN
    SELECT RAISE(ABORT, 'month_snapshot_pdf rows are immutable');
END;

CREATE VIEW month_snapshot_current AS
SELECT s.*
FROM month_snapshot AS s
WHERE NOT EXISTS (
    SELECT 1 FROM month_snapshot AS newer
    WHERE newer.supersedes_id = s.id
);
