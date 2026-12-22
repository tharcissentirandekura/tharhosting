/*!
 * Every SQL statement that reads or writes the `deployments` table, including
 * the steps that update the owning app alongside it.
 *
 * Methods are named in deploy terms rather than after SQL: `begin` records a
 * new deployment, and `mark_<status>` moves it to that [`DeploymentStatus`].
 * Each keeps the deployment and app rows consistent inside one transaction.
 */

use chrono::Utc;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::db::errors::DbError;
use crate::db::model::{DbAppStatus, Deployment, DeploymentStatus};
use crate::domain::app::AppStatus;

/** Repository for deployments. Get one from [`Database::deployments`](crate::db::database::Database::deployments). */
pub struct DeploymentRepo<'a> {
    pool: &'a SqlitePool,
}

impl<'a> DeploymentRepo<'a> {
    /** Only `Database` (and tests inside `db`) create repos. */
    pub(in crate::db) fn new(pool: &'a SqlitePool) -> Self {
        DeploymentRepo { pool }
    }

    /** The deployment with this id, if any. */
    pub async fn get(&self, id: Uuid) -> Result<Option<Deployment>, DbError> {
        const SQL: &str = "SELECT * FROM deployments WHERE id = ?";
        Ok(sqlx::query_as::<_, Deployment>(SQL)
            .bind(id)
            .fetch_optional(self.pool)
            .await?)
    }

    /** The app's deployments, newest first. */
    pub async fn list_for_app(&self, app_id: Uuid) -> Result<Vec<Deployment>, DbError> {
        const SQL: &str = "SELECT * FROM deployments WHERE app_id = ? ORDER BY created_at DESC";
        Ok(sqlx::query_as::<_, Deployment>(SQL)
            .bind(app_id)
            .fetch_all(self.pool)
            .await?)
    }

    /**
     * Records a queued deployment and marks its app as deploying. Returns
     * `false`, changing nothing, if the app doesn't exist.
     *
     * The app is updated first so the transaction takes SQLite's write lock
     * on its first statement (a read-then-write transaction can fail with
     * `SQLITE_BUSY` when another connection writes in between).
     */
    pub async fn begin(&self, dep: &Deployment) -> Result<bool, DbError> {
        const MARK_APP: &str = "UPDATE apps SET status = ?, updated_at = ? WHERE id = ?";
        const INSERT: &str = "INSERT INTO deployments
            (id, app_id, status, \"trigger\", \"commit\", image, error, created_at, finished_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)";

        let mut tx = self.pool.begin().await?;
        let marked = sqlx::query(MARK_APP)
            .bind(DbAppStatus::from(AppStatus::Deploying))
            .bind(Utc::now())
            .bind(dep.app_id)
            .execute(&mut *tx)
            .await?;
        if marked.rows_affected() == 0 {
            return Ok(false); // dropping `tx` rolls back
        }
        sqlx::query(INSERT)
            .bind(dep.id)
            .bind(dep.app_id)
            .bind(dep.status)
            .bind(dep.trigger)
            .bind(&dep.commit)
            .bind(&dep.image)
            .bind(&dep.error)
            .bind(dep.created_at)
            .bind(dep.finished_at)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    /** Marks the deployment as building. */
    pub async fn mark_building(&self, id: Uuid) -> Result<(), DbError> {
        const SQL: &str = "UPDATE deployments SET status = ? WHERE id = ?";
        sqlx::query(SQL)
            .bind(DeploymentStatus::Building)
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(())
    }

    /** Records success and makes this the app's running deployment. */
    pub async fn mark_succeeded(
        &self,
        id: Uuid,
        app_id: Uuid,
        commit: Option<String>,
        image: String,
    ) -> Result<(), DbError> {
        const DEP: &str = "UPDATE deployments
            SET status = ?, \"commit\" = ?, image = ?, finished_at = ? WHERE id = ?";
        const APP: &str = "UPDATE apps
            SET status = ?, current_deployment = ?, updated_at = ? WHERE id = ?";

        let now = Utc::now();
        let mut tx = self.pool.begin().await?;
        sqlx::query(DEP)
            .bind(DeploymentStatus::Succeeded)
            .bind(commit)
            .bind(image)
            .bind(now)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(APP)
            .bind(DbAppStatus::from(AppStatus::Running))
            .bind(id)
            .bind(now)
            .bind(app_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /**
     * Records failure. `app_status` is decided by the deploy code (the
     * previous version may still be serving); this only stores it.
     */
    pub async fn mark_failed(
        &self,
        id: Uuid,
        app_id: Uuid,
        error: &str,
        app_status: AppStatus,
    ) -> Result<(), DbError> {
        const DEP: &str = "UPDATE deployments
            SET status = ?, error = ?, finished_at = ? WHERE id = ?";
        const APP: &str = "UPDATE apps SET status = ?, updated_at = ? WHERE id = ?";

        let now = Utc::now();
        let mut tx = self.pool.begin().await?;
        sqlx::query(DEP)
            .bind(DeploymentStatus::Failed)
            .bind(error)
            .bind(now)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(APP)
            .bind(DbAppStatus::from(app_status))
            .bind(now)
            .bind(app_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /**
     * Closes out work a previous process left mid-flight: queued or building
     * deployments become failed, deploying apps become failed. Returns how
     * many deployments were affected.
     */
    pub async fn recover_interrupted(&self) -> Result<u64, DbError> {
        const REASON: &str = "interrupted: tharhosting restarted mid-deploy";
        const DEPS: &str = "UPDATE deployments
            SET status = 'failed', error = ?, finished_at = ?
            WHERE status IN ('queued', 'building')";
        const APPS: &str = "UPDATE apps SET status = 'failed', updated_at = ?
            WHERE status = 'deploying'";

        let now = Utc::now();
        let mut tx = self.pool.begin().await?;
        let deps = sqlx::query(DEPS)
            .bind(REASON)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        sqlx::query(APPS).bind(now).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(deps.rows_affected())
    }
}
