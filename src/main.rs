use actix_web::{web, App, HttpServer};
use dotenvy::dotenv;
use sqlx::postgres::PgPoolOptions;
use std::env;
use tracing_subscriber::{fmt, EnvFilter};

mod db;
mod handlers;
mod models;

#[actix_web::main]
async fn main() -> anyhow::Result<()> {
    dotenv().ok();

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    fmt().with_env_filter(filter).init();

    let database_url =
        env::var("DATABASE_URL").unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/wallet".to_string());
    let server_addr = env::var("SERVER_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(20)
        .connect(&database_url)
        .await?;

    tracing::info!("listening on {}", server_addr);
    HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(pool.clone()))
            .route("/v1/health", web::get().to(handlers::health))
            .route("/v1/wallets/{user_id}/balances", web::get().to(handlers::get_balances))
            .route("/v1/transactions/topup", web::post().to(handlers::topup))
            .route("/v1/transactions/bonus", web::post().to(handlers::bonus))
            .route("/v1/transactions/spend", web::post().to(handlers::spend))
            .route("/v1/transactions/{transaction_id}", web::get().to(handlers::get_transaction))
    })
    .bind(server_addr)?
    .run()
    .await?;

    Ok(())
}

