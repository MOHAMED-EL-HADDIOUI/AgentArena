//! arena-api: Axum transport. DTOs only, no domain leakage beyond serializable types.

use arena_core::{Run, RunId};
use arena_events::EventBus;
use arena_runner::Runner;
use arena_scheduler::Scheduler;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{
        sse::{Event as SseEvent, Sse},
        IntoResponse, Json,
    },
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use tokio_stream::wrappers::ReceiverStream;

#[derive(Clone)]
pub struct AppState {
    pub scheduler: Arc<Scheduler>,
    pub runner: Arc<Runner>,
    pub events: Arc<dyn EventBus>,
    pub tasks: Arc<tokio::sync::Mutex<HashMap<String, String>>>,
}

#[derive(Debug, Deserialize)]
pub struct CreateRunRequest {
    pub agent: String,
    #[serde(default)]
    pub task_yaml: Option<String>,
    #[serde(default)]
    pub task_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RunResponse {
    pub id: String,
    pub agent: String,
    pub task_id: String,
    pub status: String,
    pub score: Option<f64>,
    pub created_at: String,
}

impl From<&Run> for RunResponse {
    fn from(r: &Run) -> Self {
        Self {
            id: r.id.to_string(),
            agent: r.agent_name.clone(),
            task_id: r.task_id.clone(),
            status: format!("{:?}", r.status).to_lowercase(),
            score: r.score.as_ref().map(|s| s.composite),
            created_at: r.created_at.to_rfc3339(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    #[serde(default = "default_limit")]
    pub limit: usize,
}
fn default_limit() -> usize {
    50
}

async fn create_run(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateRunRequest>,
) -> impl IntoResponse {
    let task_yaml = if let Some(y) = req.task_yaml {
        y
    } else if let Some(tid) = req.task_id {
        let tasks = state.tasks.lock().await;
        match tasks.get(&tid) {
            Some(y) => y.clone(),
            None => {
                return (
                    StatusCode::NOT_FOUND,
                    Json(serde_json::json!({"error": format!("unknown task {tid}")})),
                )
                    .into_response()
            }
        }
    } else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "task_yaml or task_id required"})),
        )
            .into_response();
    };
    match state.scheduler.submit(&req.agent, &task_yaml).await {
        Ok(run) => (
            StatusCode::CREATED,
            Json(serde_json::to_value(RunResponse::from(&run)).unwrap()),
        )
            .into_response(),
        Err(e) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn list_runs(
    State(state): State<Arc<AppState>>,
    Query(q): Query<ListQuery>,
) -> impl IntoResponse {
    match state.runner.runs.list(q.limit.min(200)).await {
        Ok(runs) => {
            let v: Vec<RunResponse> = runs.iter().map(RunResponse::from).collect();
            (StatusCode::OK, Json(serde_json::to_value(v).unwrap())).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn get_run(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> impl IntoResponse {
    let run_id: RunId = match id.parse() {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "bad id"})),
            )
                .into_response()
        }
    };
    match state.runner.runs.get(run_id).await {
        Ok(Some(r)) => (
            StatusCode::OK,
            Json(serde_json::to_value(RunResponse::from(&r)).unwrap()),
        )
            .into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "not found"})),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn cancel_run(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let run_id: RunId = match id.parse() {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "bad id"})),
            )
                .into_response()
        }
    };
    match state.scheduler.cancel(&run_id).await {
        Ok(true) => (StatusCode::OK, Json(serde_json::json!({"cancelled": true}))).into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"cancelled": false})),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn run_events(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let run_id: RunId = match id.parse() {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "bad id"})),
            )
                .into_response()
        }
    };
    match state.events.list(run_id).await {
        Ok(ev) => (StatusCode::OK, Json(serde_json::to_value(ev).unwrap())).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn run_artifacts(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let run_id: RunId = match id.parse() {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "bad id"})),
            )
                .into_response()
        }
    };
    match state.runner.artifacts.list(run_id).await {
        Ok(a) => (StatusCode::OK, Json(serde_json::to_value(a).unwrap())).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn run_evaluation(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let run_id: RunId = match id.parse() {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "bad id"})),
            )
                .into_response()
        }
    };
    // evaluation.json artifact is source of truth for MVP
    match state.runner.artifacts.get(run_id, "evaluation.json").await {
        Ok(bytes) => {
            let v: serde_json::Value =
                serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
            (StatusCode::OK, Json(v)).into_response()
        }
        Err(_) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "no evaluation yet"})),
        )
            .into_response(),
    }
}

async fn stream_events(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let run_id: RunId = match id.parse() {
        Ok(v) => v,
        Err(_) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": "bad id"})),
            )
                .into_response()
        }
    };
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<SseEvent, Infallible>>(32);
    let events = state.events.clone();
    tokio::spawn(async move {
        let mut last = 0usize;
        for _ in 0..60 {
            if let Ok(ev) = events.list(run_id).await {
                if ev.len() > last {
                    for e in &ev[last..] {
                        let data = serde_json::to_string(e).unwrap_or_default();
                        let _ = tx.send(Ok(SseEvent::default().data(data))).await;
                    }
                    last = ev.len();
                }
                // stop when terminal event seen
                if ev
                    .iter()
                    .any(|e| e.event_type == "run.completed" || e.event_type == "run.failed")
                {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    });
    Sse::new(ReceiverStream::new(rx)).into_response()
}

async fn list_agents() -> impl IntoResponse {
    let agents = arena_agent::builtin_agents();
    let v: Vec<serde_json::Value> = agents
        .into_iter()
        .map(|(name, desc)| serde_json::json!({"name": name, "description": desc}))
        .collect();
    (StatusCode::OK, Json(serde_json::Value::Array(v))).into_response()
}

async fn create_agent(Json(body): Json<serde_json::Value>) -> impl IntoResponse {
    (StatusCode::CREATED, Json(body)).into_response()
}

async fn list_tasks(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let tasks = state.tasks.lock().await;
    let v: Vec<serde_json::Value> = tasks.keys().map(|k| serde_json::json!({"id": k})).collect();
    (StatusCode::OK, Json(serde_json::Value::Array(v))).into_response()
}

async fn create_task(
    State(state): State<Arc<AppState>>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let yaml = body.get("task_yaml").and_then(|v| v.as_str()).unwrap_or("");
    match arena_task::validate_task_yaml(yaml) {
        Ok(t) => {
            state
                .tasks
                .lock()
                .await
                .insert(t.id.clone(), yaml.to_string());
            (StatusCode::CREATED, Json(serde_json::json!({"id": t.id}))).into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, Json(arena_observability::health_payload())).into_response()
}

async fn ready() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(arena_observability::ready_payload(true)),
    )
        .into_response()
}

async fn metrics() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(serde_json::json!({"runs_total": 0, "version": env!("CARGO_PKG_VERSION")})),
    )
        .into_response()
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/runs", post(create_run).get(list_runs))
        .route("/api/v1/runs/{id}", get(get_run))
        .route("/api/v1/runs/{id}/cancel", post(cancel_run))
        .route("/api/v1/runs/{id}/events", get(run_events))
        .route("/api/v1/runs/{id}/events/stream", get(stream_events))
        .route("/api/v1/runs/{id}/artifacts", get(run_artifacts))
        .route("/api/v1/runs/{id}/evaluation", get(run_evaluation))
        .route("/api/v1/agents", get(list_agents).post(create_agent))
        .route("/api/v1/tasks", get(list_tasks).post(create_task))
        .route("/api/v1/health", get(health))
        .route("/api/v1/ready", get(ready))
        .route("/api/v1/metrics", get(metrics))
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/metrics", get(metrics))
        .with_state(state)
}
