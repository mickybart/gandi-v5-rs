use config::{Config, ConfigError, File};
use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct AppConfig {
    #[serde(default = "default_listen")]
    pub(crate) listen: String,
    #[serde(default = "default_health_listen")]
    pub(crate) health_listen: String,
    pub(crate) filters: Vec<String>,
    pub(crate) pat: String,
    #[serde(default)]
    pub(crate) dry_run: bool,
}

fn default_listen() -> String {
    "0.0.0.0:8888".to_string()
}

fn default_health_listen() -> String {
    "0.0.0.0:8080".to_string()
}

impl AppConfig {
    pub(crate) fn new(path: &str) -> Result<Self, ConfigError> {
        Config::builder()
            .add_source(File::with_name(path))
            .build()?
            .try_deserialize()
    }
}
