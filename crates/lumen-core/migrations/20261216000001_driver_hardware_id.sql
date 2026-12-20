-- Driver install provenance for HTTP download tasks (ADR-010).
-- Existing databases get the column via this migration; new databases run
-- 20241205000001_initial.sql first and then this ALTER.
ALTER TABLE download_tasks ADD COLUMN driver_hardware_id TEXT;
