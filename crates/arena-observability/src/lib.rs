//! arena-observability: tracing + health.

use tracing_subscriber::{fmt, prelude::*, EnvFilter};

pub fn init_tracing(service: &str) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().json().with_target(true))
        .try_init();
    tracing::info!(service = service, "tracing initialized");
}

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn health_payload() -> serde_json::Value {
    serde_json::json!({"status":"ok","version":VERSION})
}

pub fn ready_payload(deps_ok: bool) -> serde_json::Value {
    serde_json::json!({"ready":deps_ok,"version":VERSION})
}
