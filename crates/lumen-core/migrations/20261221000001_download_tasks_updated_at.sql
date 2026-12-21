-- Add the updated_at column used by download task persistence queries.
-- The initial schema omitted it, so every save/progress write failed silently
-- and interrupted downloads could not be restored after a restart.
ALTER TABLE download_tasks ADD COLUMN updated_at TEXT;
