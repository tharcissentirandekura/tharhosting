-- Add migration script here

-- CREATE TABLE IF NOT EXISTS jobs (
--     id BLOB NOT NULL PRIMARY KEY,
--     app_id BLOB,
--     created_at TEXT NOT NULL,
--     claimed_at TEXT,
--     finished_at TEXT,

--     FOREIGN KEY (app_id) 
--         REFERENCES apps (id) 
--         ON DELETE CASCADE
-- )

-- CREATE INDEX idx_jobs_id
--     ON jobs(id);
-- CREATE INDEX idx_jobs_created_at
--     ON jobs(id,created_at DESC);