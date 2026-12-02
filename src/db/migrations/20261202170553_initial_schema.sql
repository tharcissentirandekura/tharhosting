-- Add migration script here
CREATE TABLE apps (
    id BLOB NOT NULL PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    repo_url TEXT NOT NULL,
    branch TEXT NOT NULL,
    dockerfile TEXT NOT NULL DEFAULT 'Dockerfile',

    container_port INTEGER NOT NULL
        CHECK (container_port BETWEEN 1 AND 65535),

    host_port INTEGER NOT NULL UNIQUE
        CHECK (host_port BETWEEN 1 AND 65535),

    env TEXT NOT NULL DEFAULT '{}'
        CHECK (json_valid(env)),

    status TEXT NOT NULL DEFAULT 'created'
        CHECK (status IN (
            'created',
            'deploying',
            'running',
            'stopped',
            'failed'
        )),

    current_deployment BLOB,

    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,

    FOREIGN KEY (current_deployment)
        REFERENCES deployments(id)
        ON DELETE SET NULL
);

CREATE TABLE deployments (
    id BLOB NOT NULL PRIMARY KEY,
    app_id BLOB NOT NULL,

    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN (
            'queued',
            'building',
            'succeeded',
            'failed'
        )),

    trigger TEXT NOT NULL
        CHECK (trigger IN ('manual', 'webhook')),

    "commit" TEXT,
    image TEXT,
    error TEXT,

    created_at TEXT NOT NULL,
    finished_at TEXT,

    FOREIGN KEY (app_id)
        REFERENCES apps(id)
        ON DELETE CASCADE
);

CREATE INDEX idx_deployments_app_id
    ON deployments(app_id);

CREATE INDEX idx_deployments_app_created_at
    ON deployments(app_id, created_at DESC);