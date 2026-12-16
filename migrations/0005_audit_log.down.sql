DROP TRIGGER IF EXISTS audit_log_no_delete;
DROP TRIGGER IF EXISTS audit_log_no_update;
DROP INDEX IF EXISTS audit_log_entity;
DROP INDEX IF EXISTS audit_log_at;
DROP TABLE IF EXISTS audit_log;
