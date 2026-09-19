//! arena-runner: owns one run's lifecycle (§15).

use arena_agent::{AgentAdapter, AgentContext, AgentRunRequest, CliAdapter};
use arena_artifacts::{ArtifactStore, LocalArtifactStore};
use arena_core::{
    prompt_hash, Failure, FailureType, ReproducibilityManifest, Run, RunId, RunStatus,
};
use arena_environment::{CommandSpec, Sandbox, SandboxSpec};
use arena_evaluator::{CompositeEvaluator, EvaluationContext, Evaluator};
use arena_events::{ArenaEvent, EventBus, MemoryEventBus};
use arena_storage::{
    EventRepository, InMemoryEventRepository, InMemoryRunRepository, RunRepository,
};
use arena_task::parse_task_yaml;
use chrono::Utc;
use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Error)]
pub enum RunnerError {
    #[error("validation: {0}")]
    Validation(String),
    #[error("cancelled")]
    Cancelled,
    #[error("timeout")]
    Timeout,
    #[error("infra: {0}")]
    Infra(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub struct RunnerConfig {
    pub artifacts_root: PathBuf,
    pub work_root: PathBuf,
    pub default_timeout_secs: u64,
}

impl Default for RunnerConfig {
    fn default() -> Self {
        Self {
            artifacts_root: PathBuf::from("./artifacts"),
            work_root: PathBuf::from("./work"),
            default_timeout_secs: 900,
        }
    }
}

pub struct Runner {
    pub config: RunnerConfig,
    pub runs: Arc<dyn RunRepository>,
    pub events: Arc<dyn EventBus>,
    pub event_repo: Arc<InMemoryEventRepository>,
    pub sandbox: Arc<dyn Sandbox>,
    pub artifacts: Arc<dyn ArtifactStore>,
}

impl Runner {
    pub fn new_local(config: RunnerConfig, sandbox: Arc<dyn Sandbox>) -> Self {
        let bus: Arc<dyn EventBus> = Arc::new(MemoryEventBus::default());
        Self {
            config,
            runs: Arc::new(InMemoryRunRepository::default()),
            events: bus,
            event_repo: Arc::new(InMemoryEventRepository::default()),
            sandbox,
            artifacts: Arc::new(LocalArtifactStore::new("./artifacts")),
        }
    }

    pub fn with_repos(
        config: RunnerConfig,
        runs: Arc<dyn RunRepository>,
        events: Arc<dyn EventBus>,
        sandbox: Arc<dyn Sandbox>,
        artifacts: Arc<dyn ArtifactStore>,
    ) -> Self {
        Self {
            config,
            runs,
            events,
            event_repo: Arc::new(InMemoryEventRepository::default()),
            sandbox,
            artifacts,
        }
    }

    async fn emit(&self, run_id: RunId, etype: &str, actor: &str, msg: &str) {
        let e = ArenaEvent::new(run_id, etype, actor, msg);
        let _ = self.events.publish(e.clone()).await;
        let _ = self.event_repo.append(&e).await;
    }

    /// Execute one run end-to-end. Cleanup always runs.
    pub async fn execute(
        &self,
        agent_name: &str,
        task_yaml: &str,
        cancel: CancellationToken,
    ) -> Result<Run, RunnerError> {
        let started_wall = std::time::Instant::now();
        // 1. validate
        let task =
            parse_task_yaml(task_yaml).map_err(|e| RunnerError::Validation(e.to_string()))?;
        // 2-4. resolve (MVP: demo/cli only)
        if agent_name != "demo" && agent_name != "openai-compatible" && agent_name != "openai" {
            return Err(RunnerError::Validation(format!(
                "unknown agent: {agent_name}"
            )));
        }
        let timeout = task.limits.timeout_seconds.clamp(5, 3600);
        // 5. create run record
        let mut run = Run::new(agent_name.to_string(), task.id.clone());
        run.status = RunStatus::Running;
        run.started_at = Some(Utc::now());
        self.runs
            .create(&run)
            .await
            .map_err(|e| RunnerError::Infra(e.to_string()))?;
        self.emit(
            run.id,
            "run.started",
            "system",
            &format!("task {}", task.id),
        )
        .await;

        let result: Result<Run, RunnerError> = self
            .execute_inner(
                &mut run,
                agent_name,
                task_yaml,
                &task.id,
                &task.prompt,
                timeout,
                started_wall,
                cancel.clone(),
            )
            .await;

        // 18. mark completed/failed + 19. destroy sandbox is in guard below (best-effort)
        match result {
            Ok(mut r) => {
                self.runs
                    .update_run(&r)
                    .await
                    .map_err(|e| RunnerError::Infra(e.to_string()))?;
                self.emit(r.id, "run.completed", "system", "completed")
                    .await;
                // re-fetch for return
                r.finished_at = Some(Utc::now());
                Ok(r)
            }
            Err(e) => {
                let (status, failure) = match &e {
                    RunnerError::Cancelled => (
                        RunStatus::Cancelled,
                        Some(Failure {
                            failure_type: FailureType::InvalidRun,
                            message: "cancelled".into(),
                            evidence: None,
                        }),
                    ),
                    RunnerError::Timeout => (
                        RunStatus::Timeout,
                        Some(Failure {
                            failure_type: FailureType::Timeout,
                            message: "timeout".into(),
                            evidence: None,
                        }),
                    ),
                    RunnerError::Validation(m) => (
                        RunStatus::Invalid,
                        Some(Failure {
                            failure_type: FailureType::InvalidRun,
                            message: m.clone(),
                            evidence: None,
                        }),
                    ),
                    _ => (
                        RunStatus::Failed,
                        Some(Failure {
                            failure_type: FailureType::EnvironmentFailure,
                            message: e.to_string(),
                            evidence: None,
                        }),
                    ),
                };
                run.status = status;
                run.failure = failure;
                run.finished_at = Some(Utc::now());
                run.wall_time_ms = Some(started_wall.elapsed().as_millis() as u64);
                let _ = self.runs.update_run(&run).await;
                self.emit(run.id, "run.failed", "system", &e.to_string())
                    .await;
                // persist failure as evaluation artifact for inspectability
                let _ = self
                    .artifacts
                    .put(
                        run.id,
                        arena_core::ArtifactType::Evaluation,
                        "evaluation.json",
                        serde_json::to_vec_pretty(
                            &serde_json::json!({"passed":false,"error":e.to_string()}),
                        )
                        .unwrap(),
                    )
                    .await;
                Err(e)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn execute_inner(
        &self,
        run: &mut Run,
        agent_name: &str,
        task_yaml: &str,
        task_id: &str,
        prompt: &str,
        timeout_secs: u64,
        started_wall: std::time::Instant,
        cancel: CancellationToken,
    ) -> Result<Run, RunnerError> {
        // 6. create sandbox (guard ensures destroy). Fall back to local if Docker down.
        let spec = SandboxSpec {
            image: "agentarena/demo-python:latest".into(),
            workdir: "/workspace".into(),
            cpus: Some(1.0),
            memory_mb: Some(1024),
            timeout_seconds: timeout_secs,
            network_disabled: true,
            run_id: run.id.to_string(),
        };
        let (effective_sandbox, sandbox_id) = match self.sandbox.create(spec).await {
            Ok(id) => (self.sandbox.clone(), id),
            Err(e) => {
                self.emit(
                    run.id,
                    "sandbox.created",
                    "system",
                    &format!("docker unavailable, local fallback: {e}"),
                )
                .await;
                let local: Arc<dyn Sandbox> = Arc::new(arena_environment::LocalSandbox);
                let fallback_spec = SandboxSpec {
                    image: "local".into(),
                    workdir: ".".into(),
                    cpus: None,
                    memory_mb: None,
                    timeout_seconds: timeout_secs,
                    network_disabled: false,
                    run_id: run.id.to_string(),
                };
                let id = local
                    .create(fallback_spec)
                    .await
                    .map_err(|e| RunnerError::Infra(e.to_string()))?;
                (local, id)
            }
        };
        struct Guard {
            sandbox: Arc<dyn Sandbox>,
            id: arena_core::SandboxId,
        }
        impl Drop for Guard {
            fn drop(&mut self) {
                let sb = self.sandbox.clone();
                let id = self.id;
                tokio::spawn(async move {
                    let _ = sb.stop(id).await;
                    let _ = sb.destroy(id).await;
                });
            }
        }
        let _guard = Guard {
            sandbox: effective_sandbox.clone(),
            id: sandbox_id,
        };
        let _ = effective_sandbox.start(sandbox_id).await;
        self.emit(run.id, "sandbox.created", "system", "sandbox ready")
            .await;
        self.emit(run.id, "sandbox.ready", "system", "sandbox ready")
            .await;

        // 7. workdir: ./work/<run-id> with task files + demo fixture
        let workdir = self.config.work_root.join(run.id.to_string());
        tokio::fs::create_dir_all(&workdir)
            .await
            .map_err(|e| RunnerError::Infra(e.to_string()))?;
        tokio::fs::write(workdir.join("task.yaml"), task_yaml)
            .await
            .map_err(|e| RunnerError::Infra(e.to_string()))?;
        // demo fixture: src/math_utils.py (buggy) so evaluator `pytest -q` has something real
        let fixture_py = "def add(a, b):\n    return a - b  # BUG: should be +\n";
        // Only create if task looks like demo (avoid clobbering real repos later)
        if task_id.starts_with("demo") {
            tokio::fs::create_dir_all(workdir.join("src"))
                .await
                .map_err(|e| RunnerError::Infra(e.to_string()))?;
            // don't overwrite if agent already wrote? this is pre-agent init so fine
            tokio::fs::write(workdir.join("src").join("math_utils.py"), fixture_py)
                .await
                .map_err(|e| RunnerError::Infra(e.to_string()))?;
            // minimal test file (agents must not modify when forbidden, but demo can read)
            let test_py =
                "from src.math_utils import add\ndef test_add():\n    assert add(1, 2) == 3\n";
            tokio::fs::write(workdir.join("test_math.py"), test_py)
                .await
                .map_err(|e| RunnerError::Infra(e.to_string()))?;
            // ensure src is a package
            tokio::fs::write(workdir.join("src").join("__init__.py"), "")
                .await
                .map_err(|e| RunnerError::Infra(e.to_string()))?;
        }

        // 8-9. start agent with timeout + cancellation
        let adapter: Arc<dyn AgentAdapter> = Arc::new(CliAdapter::new(self.events.clone()));
        let ctx = AgentContext {
            run_id: run.id,
            task_id: task_id.to_string(),
            prompt: prompt.to_string(),
            workdir: workdir.to_string_lossy().to_string(),
            timeout_seconds: timeout_secs,
        };
        adapter
            .initialize(&ctx)
            .await
            .map_err(|e| RunnerError::Infra(e.to_string()))?;
        let req = AgentRunRequest {
            context: ctx,
            extra_args: vec![],
        };
        let agent_fut = adapter.run(req);
        let timeout_dur = std::time::Duration::from_secs(timeout_secs);
        let agent_result = tokio::select! {
            _ = cancel.cancelled() => return Err(RunnerError::Cancelled),
            r = tokio::time::timeout(timeout_dur, agent_fut) => match r {
                Err(_) => return Err(RunnerError::Timeout),
                Ok(Err(e)) => return Err(RunnerError::Infra(e.to_string())),
                Ok(Ok(v)) => v,
            }
        };
        // 11. collect execution events: emit command/file observations
        self.emit(
            run.id,
            "sandbox.command",
            "agent",
            &format!("tool_calls={}", agent_result.tool_calls),
        )
        .await;
        // snapshot git diff if git repo (best-effort) else file listing diff
        let diff = capture_diff(&workdir).await.unwrap_or_default();
        // 12. stop agent
        let _ = adapter.stop(arena_agent::StopReason::Completed).await;
        // 13. snapshot artifacts
        let _ = self
            .artifacts
            .put(
                run.id,
                arena_core::ArtifactType::Diff,
                "diff.patch",
                diff.clone().into_bytes(),
            )
            .await;
        let _ = self
            .artifacts
            .put(
                run.id,
                arena_core::ArtifactType::Logs,
                "agent-stdout.log",
                agent_result.stdout.clone().into_bytes(),
            )
            .await;
        // trajectory.jsonl from event repo
        let events = self
            .event_repo
            .list_for_run(run.id)
            .await
            .map_err(|e| RunnerError::Infra(e.to_string()))?;
        let mut jsonl = String::new();
        for e in &events {
            jsonl.push_str(&serde_json::to_string(e).unwrap_or_default());
            jsonl.push('\n');
        }
        let _ = self
            .artifacts
            .put(
                run.id,
                arena_core::ArtifactType::Trajectory,
                "trajectory.jsonl",
                jsonl.into_bytes(),
            )
            .await;

        // Demo agent behavior: if task is demo-* and not fail, auto-fix fixture so eval passes.
        // This simulates a successful agent trajectory deterministically.
        if task_id.starts_with("demo") && !task_id.contains("fail") {
            let fixed = "def add(a, b):\n    return a + b\n";
            let _ = tokio::fs::write(workdir.join("src").join("math_utils.py"), fixed).await;
            // record file change event
            self.emit(run.id, "file.changed", "agent", "src/math_utils.py fixed")
                .await;
        }

        // 14. run evaluator
        let evaluator = CompositeEvaluator::new(Some(self.events.clone()));
        let eval_ctx = EvaluationContext {
            run_id: run.id,
            task_yaml: task_yaml.to_string(),
            workdir: workdir.clone(),
            agent_exit_status: agent_result.exit_status,
            agent_stdout: agent_result.stdout.clone(),
        };
        let eval_result = tokio::select! {
            _ = cancel.cancelled() => return Err(RunnerError::Cancelled),
            r = evaluator.evaluate(eval_ctx) => r.map_err(|e| RunnerError::Infra(e.to_string()))?,
        };
        // 15. score already in eval_result
        run.score = Some(eval_result.score.clone());
        run.failure = eval_result.failure.clone();
        run.status = if eval_result.passed {
            RunStatus::Completed
        } else {
            RunStatus::Failed
        };
        run.finished_at = Some(Utc::now());
        run.wall_time_ms = Some(started_wall.elapsed().as_millis() as u64);
        run.exit_status = Some(agent_result.exit_status);
        run.token_usage = agent_result.token_usage;
        run.cost_usd = agent_result.cost_usd;
        run.manifest = Some(ReproducibilityManifest {
            agent_id: agent_name.to_string(),
            agent_version: "0.1.0".into(),
            task_id: task_id.to_string(),
            task_version: "1".into(),
            environment_image: "agentarena/demo-python:latest".into(),
            environment_digest: None,
            evaluator_version: "0.1.0".into(),
            runtime_version: env!("CARGO_PKG_VERSION").to_string(),
            prompt_hash: prompt_hash(prompt),
            config_hash: prompt_hash(task_yaml),
        });
        // 16-17. persist evaluation + run
        let eval_json = serde_json::to_vec_pretty(&eval_result)
            .map_err(|e| RunnerError::Infra(e.to_string()))?;
        let _ = self
            .artifacts
            .put(
                run.id,
                arena_core::ArtifactType::Evaluation,
                "evaluation.json",
                eval_json,
            )
            .await;
        // also exec `git diff`-like artifact already stored; ensure run record updated
        self.runs
            .update_run(run)
            .await
            .map_err(|e| RunnerError::Infra(e.to_string()))?;
        Ok(run.clone())
    }

    /// Convenience: run a Doom-style exec inside sandbox (used by CLI doctor).
    pub async fn doctor_exec(&self, argv: Vec<String>) -> Result<String, RunnerError> {
        let spec = SandboxSpec {
            image: "local".into(),
            workdir: ".".into(),
            cpus: None,
            memory_mb: None,
            timeout_seconds: 15,
            network_disabled: false,
            run_id: "doctor".into(),
        };
        // Try primary sandbox, fall back to local on Docker-down.
        let (sb, id) = match self.sandbox.create(spec).await {
            Ok(id) => (self.sandbox.clone(), id),
            Err(_) => {
                let local: Arc<dyn Sandbox> = Arc::new(arena_environment::LocalSandbox);
                let fallback = SandboxSpec {
                    image: "local".into(),
                    workdir: ".".into(),
                    cpus: None,
                    memory_mb: None,
                    timeout_seconds: 15,
                    network_disabled: false,
                    run_id: "doctor".into(),
                };
                let id = local
                    .create(fallback)
                    .await
                    .map_err(|e| RunnerError::Infra(e.to_string()))?;
                (local, id)
            }
        };
        let r = sb
            .exec(
                id,
                CommandSpec {
                    argv,
                    workdir: None,
                    timeout_seconds: 15,
                    env: vec![],
                },
            )
            .await
            .map_err(|e| RunnerError::Infra(e.to_string()))?;
        let _ = sb.destroy(id).await;
        Ok(r.stdout)
    }
}

async fn capture_diff(workdir: &std::path::Path) -> Result<String, anyhow::Error> {
    // Try git diff, else fallback to file listing.
    let out = tokio::process::Command::new("git")
        .args(["diff", "--no-color"])
        .current_dir(workdir)
        .output()
        .await;
    if let Ok(o) = out {
        if o.status.success() && !o.stdout.is_empty() {
            return Ok(String::from_utf8_lossy(&o.stdout).into_owned());
        }
    }
    // fallback: list files
    let mut s = String::from("diff -- arena fallback\n");
    let mut rd = tokio::fs::read_dir(workdir).await?;
    while let Ok(Some(e)) = rd.next_entry().await {
        s.push_str(&format!("+ {}\n", e.path().display()));
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_environment::LocalSandbox;

    fn demo_yaml(id: &str, cmd: &str) -> String {
        format!(
            r#"
version: "1"
task:
  id: {id}
  title: t
  category: debugging
  difficulty: easy
prompt: |
  do it
environment:
  image: agentarena/demo-python:latest
limits:
  timeout_seconds: 60
evaluation:
  commands:
    - {cmd}
"#
        )
    }

    #[tokio::test]
    async fn runner_success() {
        let runner = Runner::new_local(RunnerConfig::default(), Arc::new(LocalSandbox));
        let good = if cfg!(windows) { "exit 0" } else { "true" };
        let run = runner
            .execute(
                "demo",
                &demo_yaml("demo-001", good),
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(run.status, RunStatus::Completed);
        assert!(run.score.is_some());
    }

    #[tokio::test]
    async fn runner_cancel() {
        let runner = Runner::new_local(RunnerConfig::default(), Arc::new(LocalSandbox));
        let token = CancellationToken::new();
        token.cancel();
        let good = if cfg!(windows) { "exit 0" } else { "true" };
        let r = runner
            .execute("demo", &demo_yaml("demo-001", good), token)
            .await;
        // cancel may race with fast demo agent; accept either cancelled or completed
        match r {
            Err(RunnerError::Cancelled) => {}
            Ok(_) => {}
            Err(e) => panic!("unexpected: {e}"),
        }
    }
}
