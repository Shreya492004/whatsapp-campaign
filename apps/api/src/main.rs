use std::net::SocketAddr;
use std::time::Duration;

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tokio::net::TcpListener;
use zenvora_api::{build_router, seed, telemetry, AppState, Config};

const USAGE: &str = "usage: zenvora-api [serve | seed-demo]";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // apps/api/.env is optional; real environment variables win. Load it by
    // path so it works from the repo root (`npm run dev:api`) as well.
    if dotenvy::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/.env")).is_err() {
        let _ = dotenvy::dotenv();
    }
    let config = Config::from_env()?;
    telemetry::init(config.log_format);
    zenvora_api::init();

    let command = std::env::args().nth(1);
    match command.as_deref() {
        None | Some("serve") => serve(config).await,
        Some("seed-demo") => seed_demo(config).await,
        Some(other) => anyhow::bail!("unknown command {other:?}\n{USAGE}"),
    }
}

async fn connect_and_migrate(config: &Config) -> anyhow::Result<PgPool> {
    let db = PgPoolOptions::new()
        .max_connections(config.db_max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .with_context(|| {
            format!(
                "could not connect to PostgreSQL at {} (is `npm run db:up` running?)",
                config.database_url_redacted()
            )
        })?;
    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .context("database migrations failed")?;
    tracing::info!("database migrations are up to date");
    Ok(db)
}

async fn serve(config: Config) -> anyhow::Result<()> {
    let db = connect_and_migrate(&config).await?;
    let addr = config.socket_addr();
    let workers = config.worker_concurrency;
    let state = AppState::from_config(db, config)?;
    let (stop_workers, stop_rx) = tokio::sync::watch::channel(false);
    let worker_handles = zenvora_api::jobs::worker::spawn(state.clone(), workers, stop_rx);
    tracing::info!(workers, "job workers started");
    let app = build_router(state);

    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("could not bind {addr}"))?;
    tracing::info!(%addr, "zenvora-api listening");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("server error")?;
    let _ = stop_workers.send(true);
    for handle in worker_handles {
        let _ = handle.await;
    }
    tracing::info!("zenvora-api stopped");
    Ok(())
}

async fn seed_demo(config: Config) -> anyhow::Result<()> {
    anyhow::ensure!(
        config.app_env == zenvora_api::config::AppEnv::Development,
        "seed-demo only runs with APP_ENV=development"
    );
    let db = connect_and_migrate(&config).await?;
    let password =
        std::env::var("DEMO_PASSWORD").unwrap_or_else(|_| seed::DEFAULT_DEMO_PASSWORD.into());
    seed::seed_demo(&db, &password).await?;
    tracing::info!("Demo Company is seeded");
    Ok(())
}

async fn shutdown_signal() {
    if let Err(err) = tokio::signal::ctrl_c().await {
        tracing::error!(%err, "could not listen for the shutdown signal");
        std::future::pending::<()>().await;
    }
    tracing::info!("shutdown signal received");
}
