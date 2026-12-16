-- DROP TABLE does not fire DELETE triggers, so the immutability triggers do not block a rollback.
DROP VIEW IF EXISTS month_snapshot_current;
DROP TRIGGER IF EXISTS month_snapshot_pdf_no_delete;
DROP TRIGGER IF EXISTS month_snapshot_pdf_no_update;
DROP TABLE IF EXISTS month_snapshot_pdf;
DROP TRIGGER IF EXISTS month_snapshot_no_delete;
DROP TRIGGER IF EXISTS month_snapshot_no_update;
DROP TRIGGER IF EXISTS month_snapshot_revision_chain;
DROP INDEX IF EXISTS month_snapshot_unique_revision;
DROP TABLE IF EXISTS month_snapshot;
DROP TRIGGER IF EXISTS tax_parameters_no_update;
DROP TABLE IF EXISTS tax_parameters;
DROP TABLE IF EXISTS tax_profile;
