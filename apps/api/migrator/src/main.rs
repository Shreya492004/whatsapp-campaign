use anyhow::Context;
use sqlx::postgres::PgPoolOptions;

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    if dotenvy::from_path(concat!(env!("CARGO_MANIFEST_DIR"), "/../.env")).is_err() {
        let _ = dotenvy::dotenv();
    }
    let url = std::env::var("DATABASE_URL").context("DATABASE_URL is not set")?;
    let db = PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .context("could not connect to PostgreSQL (is `npm run db:up` running?)")?;
    sqlx::migrate!("../migrations")
        .run(&db)
        .await
        .context("migrations failed")?;
    println!("migrations are up to date");
    Ok(())
}
