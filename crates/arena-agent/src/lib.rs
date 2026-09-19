//! arena-agent: adapter interfaces + CliAdapter + demo + OpenAI-compatible stub.

use arena_core::{AgentCapabilities, RunId};
use arena_events::{ArenaEvent, EventBus};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AgentError {
    #[error("init failed: {0}")]
    Init(String),
    #[error("run failed: {0}")]
    Run(String),
    #[error("cancelled")]
    Cancelled,
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentContext {
    pub run_id: RunId,
    pub task_id: String,
    pub prompt: String,
    pub workdir: String,
    pub timeout_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRunRequest {
    pub context: AgentContext,
    pub extra_args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRunResult {
    pub exit_status: i32,
    pub stdout: String,
    pub stderr: String,
    pub tool_calls: u32,
    pub token_usage: Option<u64>,
    pub cost_usd: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Completed,
    Cancelled,
    Timeout,
}

#[async_trait]
pub trait AgentAdapter: Send + Sync {
    async fn initialize(&self, context: &AgentContext) -> Result<(), AgentError>;
    async fn run(&self, request: AgentRunRequest) -> Result<AgentRunResult, AgentError>;
    async fn stop(&self, reason: StopReason) -> Result<(), AgentError>;
    fn capabilities(&self) -> AgentCapabilities;
    fn name(&self) -> &str;
}

/// Deterministic demo CLI agent: emits observable steps, never calls paid APIs.
/// Suitable for validating infrastructure only.
pub struct CliAdapter {
    bus: Arc<dyn EventBus>,
}

impl CliAdapter {
    pub fn new(bus: Arc<dyn EventBus>) -> Self {
        Self { bus }
    }
}

#[async_trait]
impl AgentAdapter for CliAdapter {
    async fn initialize(&self, context: &AgentContext) -> Result<(), AgentError> {
        self.bus
            .publish(ArenaEvent::new(
                context.run_id,
                "agent.started",
                "agent",
                &format!("demo agent init for task {}", context.task_id),
            ))
            .await
            .map_err(|e| AgentError::Init(e.to_string()))?;
        Ok(())
    }

    async fn run(&self, request: AgentRunRequest) -> Result<AgentRunResult, AgentError> {
        let run_id = request.context.run_id;
        // Deterministic: succeed unless task id contains "fail".
        let should_fail = request.context.task_id.contains("fail");
        let steps = vec![
            ("tool.started", "shell", "discovering tests"),
            ("tool.completed", "shell", "source inspected"),
            ("tool.completed", "shell", "patch applied"),
        ];
        let mut tool_calls = 0u32;
        for (etype, tool, msg) in steps {
            tool_calls += 1;
            self.bus
                .publish(
                    ArenaEvent::new(run_id, etype, "agent", msg)
                        .with_tool(tool)
                        .with_status("success")
                        .with_duration(50 + tool_calls as u64 * 10),
                )
                .await
                .map_err(|e| AgentError::Run(e.to_string()))?;
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
        // Emit agent output event (stdout observable)
        self.bus
            .publish(ArenaEvent::new(
                run_id,
                "agent.output",
                "agent",
                if should_fail {
                    "demo agent intentionally failing (task contains 'fail')"
                } else {
                    "demo agent completed successfully"
                },
            ))
            .await
            .map_err(|e| AgentError::Run(e.to_string()))?;

        self.bus
            .publish(ArenaEvent::new(
                run_id,
                if should_fail {
                    "agent.failed"
                } else {
                    "agent.completed"
                },
                "agent",
                "demo finished",
            ))
            .await
            .map_err(|e| AgentError::Run(e.to_string()))?;

        Ok(AgentRunResult {
            exit_status: if should_fail { 1 } else { 0 },
            stdout: "demo agent stdout".into(),
            stderr: String::new(),
            tool_calls,
            token_usage: Some(tool_calls as u64 * 100),
            cost_usd: Some(0.0),
        })
    }

    async fn stop(&self, _reason: StopReason) -> Result<(), AgentError> {
        Ok(())
    }

    fn capabilities(&self) -> AgentCapabilities {
        AgentCapabilities {
            tools: vec!["shell".into(), "read".into(), "patch".into()],
            max_timeout_seconds: 900,
            supports_cancel: true,
        }
    }

    fn name(&self) -> &str {
        "demo"
    }
}

/// OpenAI-compatible adapter stub for MVP: interface only, real HTTP in Phase 2.
pub struct OpenAICompatibleAdapter {
    bus: Arc<dyn EventBus>,
    pub base_url: String,
    pub model: String,
}

impl OpenAICompatibleAdapter {
    pub fn new(bus: Arc<dyn EventBus>, base_url: String, model: String) -> Self {
        Self {
            bus,
            base_url,
            model,
        }
    }
}

#[async_trait]
impl AgentAdapter for OpenAICompatibleAdapter {
    async fn initialize(&self, context: &AgentContext) -> Result<(), AgentError> {
        self.bus
            .publish(ArenaEvent::new(
                context.run_id,
                "agent.started",
                "agent",
                &format!("openai-compatible init model={}", self.model),
            ))
            .await
            .map_err(|e| AgentError::Init(e.to_string()))?;
        Ok(())
    }

    async fn run(&self, request: AgentRunRequest) -> Result<AgentRunResult, AgentError> {
        // MVP: deterministic fallback so CI never needs a paid key.
        // Real implementation will POST to {base_url}/chat/completions.
        let _ = &self.base_url;
        let cli = CliAdapter::new(self.bus.clone());
        cli.run(request).await
    }

    async fn stop(&self, _reason: StopReason) -> Result<(), AgentError> {
        Ok(())
    }

    fn capabilities(&self) -> AgentCapabilities {
        AgentCapabilities {
            tools: vec!["shell".into()],
            max_timeout_seconds: 900,
            supports_cancel: true,
        }
    }

    fn name(&self) -> &str {
        "openai-compatible"
    }
}

pub fn builtin_agents() -> Vec<(String, String)> {
    vec![
        (
            "demo".into(),
            "CliAdapter (deterministic local demo)".into(),
        ),
        (
            "openai-compatible".into(),
            "OpenAICompatibleAdapter (stub, deterministic fallback)".into(),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_events::MemoryEventBus;

    #[tokio::test]
    async fn demo_succeeds() {
        let bus: Arc<dyn EventBus> = Arc::new(MemoryEventBus::default());
        let a = CliAdapter::new(bus.clone());
        let ctx = AgentContext {
            run_id: RunId::new(),
            task_id: "demo-001".into(),
            prompt: "hi".into(),
            workdir: ".".into(),
            timeout_seconds: 60,
        };
        a.initialize(&ctx).await.unwrap();
        let r = a
            .run(AgentRunRequest {
                context: ctx.clone(),
                extra_args: vec![],
            })
            .await
            .unwrap();
        assert_eq!(r.exit_status, 0);
        let ev = bus.list(ctx.run_id).await.unwrap();
        assert!(ev.iter().any(|e| e.event_type == "agent.completed"));
    }

    #[tokio::test]
    async fn demo_fails_on_fail_task() {
        let bus: Arc<dyn EventBus> = Arc::new(MemoryEventBus::default());
        let a = CliAdapter::new(bus);
        let ctx = AgentContext {
            run_id: RunId::new(),
            task_id: "demo-fail-001".into(),
            prompt: "hi".into(),
            workdir: ".".into(),
            timeout_seconds: 60,
        };
        let r = a
            .run(AgentRunRequest {
                context: ctx,
                extra_args: vec![],
            })
            .await
            .unwrap();
        assert_eq!(r.exit_status, 1);
    }
}
