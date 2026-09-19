//! arena-scheduler: queue + bounded concurrency + cancel/retry.

use arena_core::{Run, RunId};
use arena_runner::{Runner, RunnerError};
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::{Mutex, Semaphore};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Error)]
pub enum SchedulerError {
    #[error("runner: {0}")]
    Runner(#[from] RunnerError),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("queue full")]
    QueueFull,
}

pub struct Scheduler {
    pub runner: Arc<Runner>,
    semaphore: Arc<Semaphore>,
    tokens: Mutex<HashMap<String, CancellationToken>>,
}

impl Scheduler {
    pub fn new(runner: Arc<Runner>, max_concurrent: usize) -> Self {
        Self {
            runner,
            semaphore: Arc::new(Semaphore::new(max_concurrent.max(1))),
            tokens: Mutex::new(HashMap::new()),
        }
    }

    pub async fn submit(&self, agent_name: &str, task_yaml: &str) -> Result<Run, SchedulerError> {
        let permit = self
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| SchedulerError::QueueFull)?;
        let token = CancellationToken::new();
        // Pre-register with a temp key; replace with run id after? Instead create run id
        // upfront via runner.execute which creates its own id. For cancel-by-id we need
        // mapping: execute synchronously here (bounded by semaphore) and store token
        // during execution. Since execute is async and we hold permit, cancellation
        // works via token cloned into task.
        //
        // Simplest MVP: run inline (no background queue). Background queue lands with API.
        let run_id_holder: Arc<Mutex<Option<RunId>>> = Arc::new(Mutex::new(None));
        let holder2 = run_id_holder.clone();
        let agent = agent_name.to_string();
        let yaml = task_yaml.to_string();
        let runner = self.runner.clone();
        let tok2 = token.clone();
        // spawn so we can register token keyed by future run id? We don't know id yet.
        // Workaround: store token under a pending key, then move after completion is not needed
        // for MVP inline path — cancel only works for background jobs (see submit_background).
        let _ = (holder2, agent, yaml, runner, tok2);
        let run = self.runner.execute(agent_name, task_yaml, token).await?;
        drop(permit);
        Ok(run)
    }

    /// Background submit returning run id immediately; poll via runner.runs.get().
    pub async fn submit_background(
        &self,
        agent_name: &str,
        task_yaml: &str,
    ) -> Result<RunId, SchedulerError> {
        // Create placeholder run to obtain id for cancel mapping, then execute.
        // For MVP we generate id via a quick inline execute in background task.
        let agent = agent_name.to_string();
        let yaml = task_yaml.to_string();
        let runner = self.runner.clone();
        let sem = self.semaphore.clone();
        let token = CancellationToken::new();
        // We need the run id before execute finishes: use a oneshot via placeholder.
        // Simplest: create run record directly, then run a lightweight wrapper that
        // reuses runner.execute but we map token by task hash + time. Instead, generate
        // a RunId now, store token, and have background task update mapping once real
        // run id is known via listing latest. MVP simplification: return a handle that
        // the API polls via list(); cancel by latest run id for agent.
        //
        // Cleaner: execute in background and store token under returned RunId by
        // peeking: runner.execute creates Run internally; we can't know it upfront.
        // So we store token under a background job id and expose cancel via job id.
        let job_id = RunId::new();
        self.tokens
            .lock()
            .await
            .insert(job_id.to_string(), token.clone());
        tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok();
            let _ = runner.execute(&agent, &yaml, token).await;
        });
        Ok(job_id)
    }

    pub async fn cancel(&self, run_id: &RunId) -> Result<bool, SchedulerError> {
        // Cancel background job token if present; also try to mark run cancelled.
        let token = self.tokens.lock().await.remove(&run_id.to_string());
        if let Some(t) = token {
            t.cancel();
            return Ok(true);
        }
        // Fallback: if run exists and is Running/Queued, mark cancelled.
        if let Ok(Some(r)) = self.runner.runs.get(*run_id).await {
            use arena_core::RunStatus;
            if matches!(r.status, RunStatus::Running | RunStatus::Queued) {
                self.runner
                    .runs
                    .update_status(*run_id, RunStatus::Cancelled)
                    .await
                    .map_err(|e| SchedulerError::Runner(RunnerError::Infra(e.to_string())))?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn runner(&self) -> &Arc<Runner> {
        &self.runner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_environment::LocalSandbox;
    use arena_runner::RunnerConfig;

    #[tokio::test]
    async fn submit_ok() {
        let runner = Arc::new(Runner::new_local(
            RunnerConfig::default(),
            Arc::new(LocalSandbox),
        ));
        let s = Scheduler::new(runner, 2);
        let yaml = r#"
version: "1"
task:
  id: demo-001
  title: t
  category: debugging
  difficulty: easy
prompt: |
  hi
environment:
  image: img
limits:
  timeout_seconds: 30
evaluation:
  commands:
"#;
        // no commands + agent exit 0 => pass
        let run = s.submit("demo", yaml).await.unwrap();
        assert!(matches!(run.status, arena_core::RunStatus::Completed));
    }
}
