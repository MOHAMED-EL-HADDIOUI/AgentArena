use arena_api::{router, AppState};
use arena_artifacts::LocalArtifactStore;
use arena_environment::default_sandbox;
use arena_events::MemoryEventBus;
use arena_runner::{Runner, RunnerConfig};
use arena_scheduler::Scheduler;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    arena_observability::init_tracing("arena-api");
    dotenvy::dotenv().ok();
    let max_concurrent: usize = std::env::var("ARENA_MAX_CONCURRENT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8080);

    let sandbox = default_sandbox();
    let events: Arc<dyn arena_events::EventBus> = Arc::new(MemoryEventBus::default());
    let runner = Arc::new(Runner::with_repos(
        RunnerConfig::default(),
        Arc::new(arena_storage::InMemoryRunRepository::default()),
        events.clone(),
        sandbox,
        Arc::new(LocalArtifactStore::new("./artifacts")),
    ));
    let scheduler = Arc::new(Scheduler::new(runner.clone(), max_concurrent));
    let state = Arc::new(AppState {
        scheduler,
        runner,
        events,
        tasks: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
    });
    let app = router(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("arena-api listening on {addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
