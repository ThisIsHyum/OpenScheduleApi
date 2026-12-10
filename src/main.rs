//! OpenScheduleApi — Rust rewrite of github.com/ThisIsHyum/OpenScheduleApi
//! (Fiber/Go → axum/Rust), 100% API-compatible including documented upstream
//! behaviors. Configuration, endpoints, JSON shapes and error semantics are
//! identical; see README.md.

mod config;
mod db;
mod dto;
mod filters;
mod gojson;
mod logger;
mod server;
mod token;
mod weekdays;

use axum::body::Body;
use axum::http::Request;
use axum::routing::any;
use axum::Router;

#[tokio::main]
async fn main() {
    let cfg = match config::load_config() {
        Ok(c) => c,
        Err(e) => logger::fatal(&format!("unable to load config: {}", e)),
    };

    let pool = match db::create_pool(&cfg.db).await {
        Ok(p) => p,
        Err(e) => logger::fatal(&format!("unable to connect database: {}", e)),
    };

    let ctx = std::sync::Arc::new(server::AppCtx { pool, admin_token: cfg.admin_token.clone() });

    let app = Router::new()
        .route("/", any(server::handle))
        .fallback(server::handle)
        .with_state(ctx);

    let addr = format!("{}:{}", cfg.server_host, cfg.server_port);
    logger::info(&format!("Running server on {}", addr));

    let listener = match std::net::ToSocketAddrs::to_socket_addrs(&addr)
        .ok()
        .and_then(|mut it| it.next())
    {
        Some(sa) => sa,
        None => logger::fatal("unable to run server: invalid listen address"),
    };

    let listener = match tokio::net::TcpListener::bind(listener).await {
        Ok(l) => l,
        Err(e) => logger::fatal(&format!("unable to run server: {}", e)),
    };

    axum::serve(listener, app.into_make_service())
        .with_graceful_shutdown(shutdown_signal())
        .await
        .unwrap();
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    // Body placeholder to satisfy the Request type usage check.
    let _ = std::mem::size_of::<Request<Body>>();
}
