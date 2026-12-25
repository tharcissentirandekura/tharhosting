/*!
 * Every SQL statement that reads or writes the `deployments` table, including
 * the steps that update the owning app and job alongside it.
 *
 * Methods are named in deploy terms rather than after SQL: `begin` records a
 * new deployment, and `mark_<status>` moves it to that [`DeploymentStatus`].
 * Each keeps the rows it changes consistent inside one transaction.
 */

use chrono::Utc;
use sqlx::{SqliteConnection, SqlitePool};
use uuid::Uuid;

use super::{Job, JobRepository};
use crate::db::errors::DbError;
use crate::db::model::{DbAppStatus, Deployment, DeploymentStatus};
use crate::domain::app::AppStatus;

/**
 * What startup recovery did with work a previous process left unfinished.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recovered {
    /** Jobs cut off mid-run that were put back in the queue to retry. */
    pub requeued: u64,
    /** Deployments that can't be retried and were marked failed. */
    pub failed: u64,
}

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
     * Records a queued deployment, enqueues the job that will run it, and
     * marks its app as deploying. Returns `false`, changing nothing, if the
     * app doesn't exist.
     *
     * All three writes share one transaction (the transactional outbox
     * pattern): a crash can't leave a deployment with no job to run it.
     * `previous_status` is the app's status before this deploy, saved on the
     * job so a failed deploy can restore it.
     *
     * The app is updated first so the transaction takes SQLite's write lock
     * on its first statement (a read-then-write transaction can fail with
     * `SQLITE_BUSY` when another connection writes in between).
     */
    pub async fn begin(
        &self,
        dep: &Deployment,
        previous_status: AppStatus,
    ) -> Result<bool, DbError> {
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
        // After the insert: `jobs.deployment_id` references this deployment.
        JobRepository::enqueue_in(&mut tx, dep.app_id, dep.id, previous_status).await?;
        tx.commit().await?;
        Ok(true)
    }

    /**
     * Marks a queued deployment as building. Returns `false`, changing
     * nothing, if it doesn't exist or isn't queued: a deployment that has
     * already succeeded or failed must not run again.
     */
    pub async fn mark_building(&self, id: Uuid) -> Result<bool, DbError> {
        const SQL: &str = "UPDATE deployments SET status = ? WHERE id = ? AND status = 'queued'";
        let result = sqlx::query(SQL)
            .bind(DeploymentStatus::Building)
            .bind(id)
            .execute(self.pool)
            .await?;
        Ok(result.rows_affected() == 1)
    }

    /**
     * Records that the deployment `job` ran has succeeded: finishes the job
     * and makes this the app's running deployment, in one transaction.
     * Returns `false`, changing nothing, if the job isn't running.
     */
    pub async fn mark_succeeded(
        &self,
        job: &Job,
        commit: Option<String>,
        image: String,
    ) -> Result<bool, DbError> {
        const DEP: &str = "UPDATE deployments
            SET status = ?, \"commit\" = ?, image = ?, finished_at = ? WHERE id = ?";
        const APP: &str = "UPDATE apps
            SET status = ?, current_deployment = ?, updated_at = ? WHERE id = ?";

        let now = Utc::now();
        let mut tx = self.pool.begin().await?;
        if !JobRepository::mark_finished_in(&mut tx, job.id).await? {
            return Ok(false); // dropping `tx` rolls back
        }
        sqlx::query(DEP)
            .bind(DeploymentStatus::Succeeded)
            .bind(commit)
            .bind(image)
            .bind(now)
            .bind(job.deployment_id)
            .execute(&mut *tx)
            .await?;
        let app_status = Self::pass_on_status(&mut tx, job.app_id, AppStatus::Running).await?;
        sqlx::query(APP)
            .bind(DbAppStatus::from(app_status))
            .bind(job.deployment_id)
            .bind(now)
            .bind(job.app_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    /**
     * Records that the deployment `job` ran has failed, along with the job
     * and the app, in one transaction. `app_status` is decided by the worker
     * (the previous version may still be serving); this only stores it.
     * Returns `false`, changing nothing, if the job isn't running.
     */
    pub async fn mark_failed(
        &self,
        job: &Job,
        error: &str,
        app_status: AppStatus,
    ) -> Result<bool, DbError> {
        const DEP: &str = "UPDATE deployments
            SET status = ?, error = ?, finished_at = ? WHERE id = ?";
        const APP: &str = "UPDATE apps SET status = ?, updated_at = ? WHERE id = ?";

        let now = Utc::now();
        let mut tx = self.pool.begin().await?;
        if !JobRepository::mark_failed_in(&mut tx, job.id, error).await? {
            return Ok(false); // dropping `tx` rolls back
        }
        sqlx::query(DEP)
            .bind(DeploymentStatus::Failed)
            .bind(error)
            .bind(now)
            .bind(job.deployment_id)
            .execute(&mut *tx)
            .await?;
        let app_status = Self::pass_on_status(&mut tx, job.app_id, app_status).await?;
        sqlx::query(APP)
            .bind(DbAppStatus::from(app_status))
            .bind(now)
            .bind(job.app_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    /**
     * Tells the app's waiting deploys that the one before them left the app in
     * `status`, so they can restore it if they fail early. They were queued
     * while the app was deploying, so they couldn't know it then.
     *
     * Returns the status to save on the app: still deploying if another deploy
     * is waiting, otherwise `status`.
     */
    async fn pass_on_status(
        conn: &mut SqliteConnection,
        app_id: Uuid,
        status: AppStatus,
    ) -> Result<AppStatus, sqlx::Error> {
        if JobRepository::set_previous_status_in(conn, app_id, status).await? {
            Ok(AppStatus::Deploying)
        } else {
            Ok(status)
        }
    }

    /**
     * Handles work a previous process left mid-flight, before the worker
     * starts. A restart means retry:
     *
     * - Jobs cut off while claimed or running go back in the queue, keeping
     *   their place, unless they've used up their attempts. Then they fail,
     *   so a deploy that crashes the server can't loop forever.
     * - Building deployments whose job was requeued go back to queued.
     * - Queued or building deployments with no queued job left (attempts
     *   used up, or created before the job queue existed) become failed,
     *   and so do deploying apps with no queued job.
     *
     * Runs in one transaction.
     */
    pub async fn recover_interrupted(&self) -> Result<Recovered, DbError> {
        const MAX_ATTEMPTS: i64 = 3;
        const REASON: &str = "interrupted: tharhosting restarted mid-deploy";
        const REQUEUE_JOBS: &str = "UPDATE jobs SET status = 'queued', claimed_at = NULL
            WHERE status IN ('claimed', 'running') AND attempts < ?";
        const FAIL_JOBS: &str = "UPDATE jobs SET status = 'failed', error = ?, finished_at = ?
            WHERE status IN ('claimed', 'running')";
        const REQUEUE_DEPS: &str = "UPDATE deployments SET status = 'queued'
            WHERE status = 'building'
              AND id IN (SELECT deployment_id FROM jobs WHERE status = 'queued')";
        const FAIL_DEPS: &str = "UPDATE deployments
            SET status = 'failed', error = ?, finished_at = ?
            WHERE status IN ('queued', 'building')
              AND id NOT IN (SELECT deployment_id FROM jobs WHERE status = 'queued')";
        const FAIL_APPS: &str = "UPDATE apps SET status = 'failed', updated_at = ?
            WHERE status = 'deploying'
              AND id NOT IN (SELECT app_id FROM jobs WHERE status = 'queued')";

        let now = Utc::now();
        // open a transaction
        let mut tx: sqlx::Transaction<'_, sqlx::Sqlite> = self.pool.begin().await?;
        let requeued = sqlx::query(REQUEUE_JOBS)
            .bind(MAX_ATTEMPTS)
            .execute(&mut *tx)
            .await?;
        sqlx::query(FAIL_JOBS)
            .bind(REASON)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        sqlx::query(REQUEUE_DEPS).execute(&mut *tx).await?;
        let failed = sqlx::query(FAIL_DEPS)
            .bind(REASON)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        sqlx::query(FAIL_APPS).bind(now).execute(&mut *tx).await?;
        tx.commit().await?;

        Ok(Recovered {
            requeued: requeued.rows_affected(),
            failed: failed.rows_affected(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::db::model::Trigger;
    use crate::db::repo::AppRepo;
    use crate::db::repo::jobs::JobStatus;
    use crate::domain::app::App;

    /** Registers an app and takes one deployment of it as far as building. */
    async fn building_job(pool: &SqlitePool) -> Job {
        let now = Utc::now();
        let app = App {
            id: Uuid::new_v4(),
            name: "site".into(),
            repo_url: "https://example.com/test/site".into(),
            branch: "main".into(),
            dockerfile: App::default_dockerfile(),
            container_port: 80,
            host_port: 10002,
            env: BTreeMap::new(),
            status: AppStatus::Running,
            current_deployment: None,
            created_at: now,
            updated_at: now,
        };
        AppRepo::new(pool).insert(&app).await.unwrap();

        let deployments = DeploymentRepo::new(pool);
        let deployment = Deployment::new(app.id, Trigger::Manual);
        assert!(deployments.begin(&deployment, app.status).await.unwrap());

        let jobs = JobRepository::new(pool.clone());
        let job = jobs.claim_next_job().await.unwrap().unwrap();
        assert!(jobs.mark_running(job.id).await.unwrap());
        assert!(deployments.mark_building(deployment.id).await.unwrap());
        job
    }

    /** The saved status of the job, its deployment and its app. */
    async fn statuses(pool: &SqlitePool, job: &Job) -> (JobStatus, DeploymentStatus, AppStatus) {
        let jobs = JobRepository::new(pool.clone());
        let deployment = DeploymentRepo::new(pool).get(job.deployment_id).await;
        let app = AppRepo::new(pool).get(job.app_id).await;
        (
            jobs.find(job.id).await.unwrap().unwrap().status,
            deployment.unwrap().unwrap().status,
            app.unwrap().unwrap().status,
        )
    }

    #[sqlx::test(migrations = "src/db/migrations")]
    async fn success_is_saved_on_the_job_deployment_and_app(pool: SqlitePool) {
        let job = building_job(&pool).await;
        let deployments = DeploymentRepo::new(&pool);

        let saved = deployments.mark_succeeded(&job, None, "site:1".into());
        assert!(saved.await.unwrap());
        let succeeded = (
            JobStatus::Finished,
            DeploymentStatus::Succeeded,
            AppStatus::Running,
        );
        assert_eq!(statuses(&pool, &job).await, succeeded);

        // The job is over, so a second result must change nothing.
        let again = deployments.mark_failed(&job, "late", AppStatus::Failed);
        assert!(!again.await.unwrap());
        assert_eq!(statuses(&pool, &job).await, succeeded);
    }

    #[sqlx::test(migrations = "src/db/migrations")]
    async fn failure_is_saved_on_the_job_deployment_and_app(pool: SqlitePool) {
        let job = building_job(&pool).await;

        let saved = DeploymentRepo::new(&pool)
            .mark_failed(&job, "build failed", AppStatus::Stopped)
            .await;
        assert!(saved.unwrap());
        assert_eq!(
            statuses(&pool, &job).await,
            (
                JobStatus::Failed,
                DeploymentStatus::Failed,
                AppStatus::Stopped
            )
        );
    }

    #[sqlx::test(migrations = "src/db/migrations")]
    async fn a_result_that_cannot_be_saved_changes_nothing(pool: SqlitePool) {
        let job = building_job(&pool).await;
        let before = statuses(&pool, &job).await;

        // Make the last of the three updates fail.
        sqlx::query(
            "CREATE TRIGGER broken BEFORE UPDATE ON apps
             BEGIN SELECT RAISE(ABORT, 'broken'); END",
        )
        .execute(&pool)
        .await
        .unwrap();

        let saved = DeploymentRepo::new(&pool)
            .mark_succeeded(&job, None, "site:1".into())
            .await;
        assert!(saved.is_err());
        assert_eq!(statuses(&pool, &job).await, before);
    }

    /**
     * Two deploys queued back to back: the second must learn how the first
     * ended, or it can't restore the app if it fails early.
     */
    #[sqlx::test(migrations = "src/db/migrations")]
    async fn a_waiting_deploy_learns_how_the_one_before_it_ended(pool: SqlitePool) {
        let first = building_job(&pool).await;
        let deployments = DeploymentRepo::new(&pool);
        let jobs = JobRepository::new(pool.clone());

        // Queued while the app is deploying, so that's the status it saves.
        let second = Deployment::new(first.app_id, Trigger::Manual);
        let begun = deployments.begin(&second, AppStatus::Deploying);
        assert!(begun.await.unwrap());

        let saved = deployments.mark_succeeded(&first, None, "site:1".into());
        assert!(saved.await.unwrap());

        // Still deploying, because the second deploy hasn't run yet.
        let app = AppRepo::new(&pool).get(first.app_id).await;
        assert_eq!(app.unwrap().unwrap().status, AppStatus::Deploying);

        let job = jobs.claim_next_job().await.unwrap().unwrap();
        assert_eq!(job.deployment_id, second.id);
        assert_eq!(AppStatus::from(job.previous_status), AppStatus::Running);

        // Nothing is waiting any more, so the app gets the real result.
        assert!(jobs.mark_running(job.id).await.unwrap());
        let saved = deployments.mark_failed(&job, "build failed", job.previous_status.into());
        assert!(saved.await.unwrap());
        let app = AppRepo::new(&pool).get(first.app_id).await;
        assert_eq!(app.unwrap().unwrap().status, AppStatus::Running);
    }
}
