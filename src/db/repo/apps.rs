/*!
 * Every SQL statement that reads or writes the `apps` table.
 */

use std::collections::HashSet;

use chrono::Utc;
use sqlx::SqlitePool;
use sqlx::types::Json;
use uuid::Uuid;

use crate::db::errors::DbError;
use crate::db::model::{AppRow, DbAppStatus};
use crate::domain::app::{App, AppPatch, AppStatus};

/** Repository for apps. Get one from [`Database::apps`](crate::db::database::Database::apps). */
pub struct AppRepo<'a> {
    pool: &'a SqlitePool,
}

impl<'a> AppRepo<'a> {
    /** Only `Database` (and tests inside `db`) create repos. */
    pub(in crate::db) fn new(pool: &'a SqlitePool) -> Self {
        AppRepo { pool }
    }

    /** All apps, oldest first. */
    pub async fn list(&self) -> Result<Vec<App>, DbError> {
        const SQL: &str = "SELECT * FROM apps ORDER BY created_at";
        let rows = sqlx::query_as::<_, AppRow>(SQL)
            .fetch_all(self.pool)
            .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    /** The app with this id, if any. */
    pub async fn get(&self, id: Uuid) -> Result<Option<App>, DbError> {
        const SQL: &str = "SELECT * FROM apps WHERE id = ?";
        Ok(sqlx::query_as::<_, AppRow>(SQL)
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .map(Into::into))
    }

    /** Looks an app up by UUID or, if `key` isn't a UUID, by name. */
    pub async fn find(&self, key: &str) -> Result<Option<App>, DbError> {
        const BY_NAME: &str = "SELECT * FROM apps WHERE name = ?";
        match Uuid::parse_str(key) {
            Ok(id) => self.get(id).await,
            Err(_) => Ok(sqlx::query_as::<_, AppRow>(BY_NAME)
                .bind(key)
                .fetch_optional(self.pool)
                .await?
                .map(Into::into)),
        }
    }

    /** Apps that deploy from `branch`. The webhook filters by repo URL. */
    pub async fn on_branch(&self, branch: &str) -> Result<Vec<App>, DbError> {
        const SQL: &str = "SELECT * FROM apps WHERE branch = ?";
        let rows = sqlx::query_as::<_, AppRow>(SQL)
            .bind(branch)
            .fetch_all(self.pool)
            .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    /** Host ports already assigned to apps. */
    pub async fn used_host_ports(&self) -> Result<HashSet<u16>, DbError> {
        const SQL: &str = "SELECT host_port FROM apps";
        let ports: Vec<u16> = sqlx::query_scalar(SQL).fetch_all(self.pool).await?;
        Ok(ports.into_iter().collect())
    }

    /**
     * Saves a new app.
     *
     * # Errors
     *
     * `DbError::Conflict` if the name or host port is taken, including by a
     * request that raced this one.
     */
    pub async fn insert(&self, app: &App) -> Result<(), DbError> {
        const SQL: &str = "INSERT INTO apps
            (id, name, repo_url, branch, dockerfile, container_port, host_port,
             env, status, current_deployment, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
        sqlx::query(SQL)
            .bind(app.id)
            .bind(&app.name)
            .bind(&app.repo_url)
            .bind(&app.branch)
            .bind(&app.dockerfile)
            .bind(app.container_port)
            .bind(app.host_port)
            .bind(Json(&app.env))
            .bind(DbAppStatus::from(app.status))
            .bind(app.current_deployment)
            .bind(app.created_at)
            .bind(app.updated_at)
            .execute(self.pool)
            .await?;
        Ok(())
    }

    /** Applies `patch` and returns the updated app, or `None` if it's gone. */
    pub async fn update(&self, id: Uuid, patch: AppPatch) -> Result<Option<App>, DbError> {
        const SQL: &str = "UPDATE apps SET
                repo_url       = COALESCE(?, repo_url),
                branch         = COALESCE(?, branch),
                dockerfile     = COALESCE(?, dockerfile),
                container_port = COALESCE(?, container_port),
                env            = COALESCE(?, env),
                updated_at     = ?
            WHERE id = ?
            RETURNING *";
        Ok(sqlx::query_as::<_, AppRow>(SQL)
            .bind(patch.repo_url)
            .bind(patch.branch)
            .bind(patch.dockerfile)
            .bind(patch.container_port)
            .bind(patch.env.map(Json))
            .bind(Utc::now())
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .map(Into::into))
    }

    /** Sets the app's status and returns the updated app, or `None` if it's gone. */
    pub async fn set_status(&self, id: Uuid, status: AppStatus) -> Result<Option<App>, DbError> {
        const SQL: &str = "UPDATE apps SET status = ?, updated_at = ? WHERE id = ? RETURNING *";
        Ok(sqlx::query_as::<_, AppRow>(SQL)
            .bind(DbAppStatus::from(status))
            .bind(Utc::now())
            .bind(id)
            .fetch_optional(self.pool)
            .await?
            .map(Into::into))
    }

    /**
     * Deletes the app and, through `ON DELETE CASCADE`, its deployments.
     * Returns the deleted deployment ids so the caller can remove their logs.
     */
    pub async fn delete(&self, id: Uuid) -> Result<Vec<Uuid>, DbError> {
        const DEPLOYMENT_IDS: &str = "SELECT id FROM deployments WHERE app_id = ?";
        const DELETE: &str = "DELETE FROM apps WHERE id = ?";

        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let ids: Vec<Uuid> = sqlx::query_scalar(DEPLOYMENT_IDS)
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
        sqlx::query(DELETE).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(ids)
    }
}
