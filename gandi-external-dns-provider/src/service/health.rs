use tracing::info;

use super::shutdown_signal;

pub(super) async fn start(addr: &str) -> tokio::task::JoinHandle<std::io::Result<()>> {
    let router = axum::Router::new().route(
        "/healthz",
        axum::routing::get(|| async { axum::http::StatusCode::OK }),
    );

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind health listener");

    info!(
        addr = %listener.local_addr().expect("failed to read health listener address"),
        "health endpoint listening"
    );

    tokio::spawn(async move {
        axum::serve(listener, router)
            .with_graceful_shutdown(shutdown_signal())
            .await
    })
}
