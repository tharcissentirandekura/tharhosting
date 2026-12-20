-- no-tx
PRAGMA foreign_keys = ON;
PRAGMA defer_foreign_keys = ON;

CREATE TABLE apps_new (
    id TEXT NOT NULL PRIMARY KEY,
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

    current_deployment TEXT,

    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,

    FOREIGN KEY (current_deployment)
        REFERENCES deployments_new(id)
        ON DELETE SET NULL
);

CREATE TABLE deployments_new (
    id TEXT NOT NULL PRIMARY KEY,
    app_id TEXT NOT NULL,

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
        REFERENCES apps_new(id)
        ON DELETE CASCADE
);

INSERT INTO deployments_new (
    id, app_id, status, trigger, "commit", image, error, created_at, finished_at
)
SELECT
    lower(
        substr(hex(id), 1, 8) || '-' ||
        substr(hex(id), 9, 4) || '-' ||
        substr(hex(id), 13, 4) || '-' ||
        substr(hex(id), 17, 4) || '-' ||
        substr(hex(id), 21)
    ),
    lower(
        substr(hex(app_id), 1, 8) || '-' ||
        substr(hex(app_id), 9, 4) || '-' ||
        substr(hex(app_id), 13, 4) || '-' ||
        substr(hex(app_id), 17, 4) || '-' ||
        substr(hex(app_id), 21)
    ),
    status, trigger, "commit", image, error, created_at, finished_at
FROM deployments;

INSERT INTO apps_new (
    id, name, repo_url, branch, dockerfile, container_port, host_port,
    env, status, current_deployment, created_at, updated_at
)
SELECT
    lower(
        substr(hex(id), 1, 8) || '-' ||
        substr(hex(id), 9, 4) || '-' ||
        substr(hex(id), 13, 4) || '-' ||
        substr(hex(id), 17, 4) || '-' ||
        substr(hex(id), 21)
    ),
    name, repo_url, branch, dockerfile, container_port, host_port,
    env, status,
    CASE
        WHEN current_deployment IS NOT NULL
         AND EXISTS (SELECT 1 FROM deployments d WHERE d.id = apps.current_deployment)
        THEN lower(
            substr(hex(current_deployment), 1, 8) || '-' ||
            substr(hex(current_deployment), 9, 4) || '-' ||
            substr(hex(current_deployment), 13, 4) || '-' ||
            substr(hex(current_deployment), 17, 4) || '-' ||
            substr(hex(current_deployment), 21)
        )
        ELSE NULL
    END,
    created_at, updated_at
FROM apps;

DROP TABLE deployments;
DROP TABLE apps;

ALTER TABLE apps_new RENAME TO apps;
ALTER TABLE deployments_new RENAME TO deployments;

CREATE INDEX idx_deployments_app_id
    ON deployments(app_id);

CREATE INDEX idx_deployments_app_created_at
    ON deployments(app_id, created_at DESC);

CREATE INDEX idx_deployments_app_status
    ON deployments(app_id, status);

PRAGMA foreign_key_check;