/*!
 * tharhosting server entry point.
 *
 * Loads `.env` (if present), reads configuration, prepares the data
 * directories, opens the database, requeues deployments interrupted by a
 * previous run, starts the background job worker, and then serves the API
 * until Ctrl-C.
 */

use tharhosting::config::Config;
use tharhosting::context::AppContext;
use tharhosting::db::database::Database;
use tharhosting::storage::DataDir;
use tharhosting::tools::github_app::GithubApp;

/**
 * Starts the server. Exits with a non-zero code on any startup error: 2 for
 * invalid configuration, 1 for anything else.
 */
#[tokio::main]
async fn main() {
    // Load `.env` if it exists. Variables already set in the real environment
    // win, and a missing file is fine. This runs first so `RUST_LOG` can be set
    // in the file too.
    dotenvy::dotenv().ok();

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            log::error!("{e}");
            std::process::exit(2);
        }
    };

    let data = DataDir::new(config.data_dir.clone());
    if let Err(e) = data.create_all() {
        log::error!(
            "cannot create the data dir layout in {}: {e}",
            data.root().display()
        );
        std::process::exit(1);
    }
    let database_path = data.database_path();
    let db = match Database::open(&database_path).await {
        Ok(db) => db,
        Err(e) => {
            log::error!("cannot open {}: {e}", database_path.display());
            std::process::exit(1);
        }
    };
    // A restart: interrupted jobs go back in the queue, before the
    // worker starts. Deployments that can't be retried are marked failed.
    match db.deployments().recover_interrupted().await {
        Ok(recovered) => {
            if recovered.requeued > 0 {
                log::warn!("requeued {} interrupted deployment(s)", recovered.requeued);
            }
            if recovered.failed > 0 {
                log::warn!(
                    "marked {} interrupted deployment(s) as failed",
                    recovered.failed
                );
            }
        }
        Err(e) => log::error!("cannot write db: {e}"),
    }

    if config.api_token.is_none() {
        log::warn!("THARHOSTING_TOKEN not set: the API is unauthenticated");
    }
    if config.webhook_secret.is_none() {
        log::warn!("THARHOSTING_WEBHOOK_SECRET not set: webhooks are not verified");
    }

    // Parse the key now so a bad key stops the server at boot, not on the first deploy.
    let github = match (&config.github_app_id, &config.github_app_key) {
        (Some(id), Some(pem)) => match GithubApp::new(id.clone(), pem.as_bytes()) {
            Ok(app) => {
                log::info!("GitHub App {id} configured: private repos can be cloned");
                Some(app)
            }
            Err(e) => {
                log::error!("{e}");
                std::process::exit(2);
            }
        },
        (None, None) => None,
        _ => {
            log::error!(
                "set both THARHOSTING_GITHUB_APP_ID and THARHOSTING_GITHUB_APP_KEY_PATH, or neither"
            );
            std::process::exit(2);
        }
    };

    let addr = format!("{}:{}", config.host, config.port);
    log::info!("data dir: {}", config.data_dir.display());

    // Build the api router.
    let tharhosting_platform_context = AppContext::new(config, db).with_github(github);

    // Built after `with_github`, so private repos can be cloned by queued deploys.
    let worker = tharhosting_platform_context.job_worker();
    tokio::spawn(async move { worker.run().await });

    let app = tharhosting::api::router(tharhosting_platform_context);
    let address_binding = tokio::net::TcpListener::bind(&addr).await;
    let listener = match address_binding {
        Ok(tcp) => tcp,
        Err(e) => {
            log::error!("cannot bind {addr}: {e}");
            std::process::exit(1);
        }
    };
    log::info!("tharhosting listening on http://{addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            log::info!("ctl+c was pressed: => shutting down");
        })
        .await
        .expect("server error");
}
