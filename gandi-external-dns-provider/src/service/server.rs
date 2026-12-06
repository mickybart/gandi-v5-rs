use std::sync::Arc;

use gandi_v5_livedns_api::{Api, Endpoint as ApiEndpoint};
use tower_http::trace::{self, TraceLayer};
use tracing::{info, Level};

use super::{Service, health, shutdown_signal};
use crate::{config::AppConfig, generated::build_router};

pub(crate) async fn run(config: AppConfig) {
    let api = Api::build(ApiEndpoint::Prod, &config.pat)
        .expect("failed to build Gandi LiveDNS API client");

    if config.dry_run {
        info!("dry-run enabled: no record will be created, updated or deleted");
    } else {
        info!("dry-run disabled: record changes will be applied to Gandi");
    }

    let service = Service {
        config: Arc::new(config),
        api,
    };

    let router = api_router(&service);

    let listener = tokio::net::TcpListener::bind(&service.config.listen)
        .await
        .expect("failed to bind listener");

    info!(addr = %listener.local_addr().expect("failed to read listener address"), "listening");

    let health_server = health::start(&service.config.health_listen).await;

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");

    health_server
        .await
        .expect("health server task panicked")
        .expect("health server error");
}

fn api_router(service: &Service) -> axum::Router {
    build_router(service.clone(), service.clone(), service.clone()).layer(
        TraceLayer::new_for_http()
            .make_span_with(trace::DefaultMakeSpan::new().level(Level::INFO))
            .on_response(trace::DefaultOnResponse::new().level(Level::INFO)),
    )
}
