use clap::Parser;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::{cli::Cli, config::AppConfig, service::run};

mod cli;
mod config;

#[allow(unused)]
mod generated;
mod service;

const DEFAULT_LOGS: &str = "info";

#[tokio::main]
async fn main() {
    // Enable tracing.
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| DEFAULT_LOGS.into()),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .compact()
                .with_target(false),
        )
        .init();

    let cli = Cli::parse();

    let config = AppConfig::new(&cli.config).expect("failed to load configuration");

    run(config).await;
}
