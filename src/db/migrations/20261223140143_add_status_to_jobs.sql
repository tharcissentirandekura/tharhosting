-- Add migration script here
DROP TABLE IF EXISTS jobs;
CREATE TABLE IF NOT EXISTS jobs (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    id BLOB NOT NULL UNIQUE,
    app_id BLOB NOT NULL,
    deployment_id BLOB NOT NULL UNIQUE REFERENCES deployments (id) ON DELETE CASCADE,
    previous_status TEXT NOT NULL
        CHECK (previous_status IN ('created', 'deploying', 'running', 'stopped', 'failed')),
    -- How many times a worker has claimed this job; caps retries after restarts.
    attempts INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN (
            'queued',
            'claimed',
            'running',
            'failed',
            'finished',
            'stale'
        )),
    error TEXT,
    created_at TEXT NOT NULL,
    claimed_at TEXT,
    finished_at TEXT,

    FOREIGN KEY (app_id) 
        REFERENCES apps (id) 
        ON DELETE CASCADE
);

CREATE INDEX idx_jobs_status_seq ON jobs (status, seq);
CREATE INDEX idx_jobs_app_id ON jobs (app_id);