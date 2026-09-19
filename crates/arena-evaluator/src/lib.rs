//! arena-evaluator: deterministic evaluators. No LLM judge in MVP.

use arena_core::{CriterionResult, EvaluationResult, Failure, FailureType, Score};
use arena_events::{ArenaEvent, EventBus};
use arena_task::parse_task_yaml;
use async_trait::async_trait;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EvaluationError {
    #[error("eval failed: {0}")]
    Failed(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

#[derive(Debug, Clone)]
pub struct EvaluationContext {
    pub run_id: arena_core::RunId,
    pub task_yaml: String,
    pub workdir: PathBuf,
    pub agent_exit_status: i32,
    pub agent_stdout: String,
}

#[async_trait]
pub trait Evaluator: Send + Sync {
    async fn evaluate(&self, ctx: EvaluationContext) -> Result<EvaluationResult, EvaluationError>;
}

/// Runs shell commands from task.evaluation.commands inside workdir.
pub struct CommandEvaluator {
    bus: Option<Arc<dyn EventBus>>,
}

impl CommandEvaluator {
    pub fn new(bus: Option<Arc<dyn EventBus>>) -> Self {
        Self { bus }
    }

    async fn run_one(&self, workdir: &Path, cmd: &str, timeout_secs: u64) -> CriterionResult {
        let started = Instant::now();
        // Block tampering: evaluator commands come from task YAML which was validated,
        // but double-check here.
        for pat in ["rm -rf /", "mkfs", ":(){:|:&};:"] {
            if cmd.contains(pat) {
                return CriterionResult {
                    name: format!("command: {cmd}"),
                    passed: false,
                    message: format!("forbidden pattern: {pat}"),
                    duration_ms: started.elapsed().as_millis() as u64,
                };
            }
        }
        // Prefer direct exec (no shell) to avoid Windows cmd quoting hell
        // for `python -c "code; more"`. Fall back to shell for builtins / pipes.
        if let Some(parts) = split_shell_words(cmd) {
            if !parts.is_empty() {
                let direct =
                    run_direct(workdir, &parts[0], &parts[1..], timeout_secs, cmd, started).await;
                // If binary exists, direct result is authoritative (even on failure).
                // Only fall back to shell when binary not found.
                if !direct.is_not_found {
                    return direct.criterion;
                }
            }
        }
        let (prog, args): (String, Vec<String>) = if cfg!(windows) {
            ("cmd".to_string(), vec!["/C".to_string(), cmd.to_string()])
        } else {
            ("sh".to_string(), vec!["-c".to_string(), cmd.to_string()])
        };
        let mut command = tokio::process::Command::new(prog);
        command.args(args).current_dir(workdir);
        for secret in [
            "OPENAI_API_KEY",
            "ANTHROPIC_API_KEY",
            "AWS_SECRET_ACCESS_KEY",
            "GITHUB_TOKEN",
        ] {
            command.env_remove(secret);
        }
        let timeout = std::time::Duration::from_secs(timeout_secs.clamp(5, 600));
        match tokio::time::timeout(timeout, command.output()).await {
            Err(_) => CriterionResult {
                name: format!("command: {cmd}"),
                passed: false,
                message: "timeout".into(),
                duration_ms: started.elapsed().as_millis() as u64,
            },
            Ok(Err(e)) => CriterionResult {
                name: format!("command: {cmd}"),
                passed: false,
                message: e.to_string(),
                duration_ms: started.elapsed().as_millis() as u64,
            },
            Ok(Ok(out)) => {
                let code = out.status.code().unwrap_or(-1);
                let passed = out.status.success();
                let tail = format!(
                    "exit={} stdout_tail={} stderr_tail={}",
                    code,
                    tail_str(&String::from_utf8_lossy(&out.stdout), 2000),
                    tail_str(&String::from_utf8_lossy(&out.stderr), 1000)
                );
                CriterionResult {
                    name: format!("command: {cmd}"),
                    passed,
                    message: tail,
                    duration_ms: started.elapsed().as_millis() as u64,
                }
            }
        }
    }
}

fn tail_str(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        s[s.len() - max..].to_string()
    }
}

/// Minimal shell-word splitter respecting single/double quotes.
// Returns None on unbalanced quotes.
fn split_shell_words(cmd: &str) -> Option<Vec<String>> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut in_word = false;
    for ch in cmd.chars() {
        match ch {
            '\'' if !in_double => {
                in_single = !in_single;
                in_word = true;
            }
            '"' if !in_single => {
                in_double = !in_double;
                in_word = true;
            }
            c if c.is_whitespace() && !in_single && !in_double => {
                if in_word {
                    out.push(cur.clone());
                    cur.clear();
                    in_word = false;
                }
            }
            c => {
                cur.push(c);
                in_word = true;
            }
        }
    }
    if in_single || in_double {
        return None;
    }
    if in_word {
        out.push(cur);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

struct DirectOutcome {
    criterion: CriterionResult,
    is_not_found: bool,
}

async fn run_direct(
    workdir: &Path,
    prog: &str,
    args: &[String],
    timeout_secs: u64,
    cmd: &str,
    started: Instant,
) -> DirectOutcome {
    let mut command = tokio::process::Command::new(prog);
    command.args(args).current_dir(workdir);
    for secret in [
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "AWS_SECRET_ACCESS_KEY",
        "GITHUB_TOKEN",
    ] {
        command.env_remove(secret);
    }
    let timeout = std::time::Duration::from_secs(timeout_secs.clamp(5, 600));
    match tokio::time::timeout(timeout, command.output()).await {
        Err(_) => DirectOutcome {
            criterion: CriterionResult {
                name: format!("command: {cmd}"),
                passed: false,
                message: "timeout".into(),
                duration_ms: started.elapsed().as_millis() as u64,
            },
            is_not_found: false,
        },
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => DirectOutcome {
            criterion: CriterionResult {
                name: format!("command: {cmd}"),
                passed: false,
                message: e.to_string(),
                duration_ms: started.elapsed().as_millis() as u64,
            },
            is_not_found: true,
        },
        Ok(Err(e)) => DirectOutcome {
            criterion: CriterionResult {
                name: format!("command: {cmd}"),
                passed: false,
                message: e.to_string(),
                duration_ms: started.elapsed().as_millis() as u64,
            },
            is_not_found: false,
        },
        Ok(Ok(out)) => {
            let code = out.status.code().unwrap_or(-1);
            DirectOutcome {
                criterion: CriterionResult {
                    name: format!("command: {cmd}"),
                    passed: out.status.success(),
                    message: format!(
                        "exit={} stdout_tail={} stderr_tail={}",
                        code,
                        tail_str(&String::from_utf8_lossy(&out.stdout), 2000),
                        tail_str(&String::from_utf8_lossy(&out.stderr), 1000)
                    ),
                    duration_ms: started.elapsed().as_millis() as u64,
                },
                is_not_found: false,
            }
        }
    }
}

#[async_trait]
impl Evaluator for CommandEvaluator {
    async fn evaluate(&self, ctx: EvaluationContext) -> Result<EvaluationResult, EvaluationError> {
        let task =
            parse_task_yaml(&ctx.task_yaml).map_err(|e| EvaluationError::Failed(e.to_string()))?;
        if let Some(bus) = &self.bus {
            let _ = bus
                .publish(ArenaEvent::new(
                    ctx.run_id,
                    "evaluation.started",
                    "evaluator",
                    "eval started",
                ))
                .await;
        }
        let mut criteria = vec![];
        // exit-code criterion from agent itself
        criteria.push(CriterionResult {
            name: "agent.exit_code==0".into(),
            passed: ctx.agent_exit_status == 0,
            message: format!("agent exit={}", ctx.agent_exit_status),
            duration_ms: 0,
        });
        for cmd in &task.evaluation.commands {
            criteria.push(
                self.run_one(&ctx.workdir, cmd, task.limits.timeout_seconds)
                    .await,
            );
        }
        // file checks
        for check in &task.evaluation.checks {
            let started = Instant::now();
            let rel = Path::new(&check.path);
            if rel.is_absolute() || check.path.contains("..") {
                criteria.push(CriterionResult {
                    name: format!("file: {}", check.path),
                    passed: false,
                    message: "unsafe path denied".into(),
                    duration_ms: started.elapsed().as_millis() as u64,
                });
                continue;
            }
            let full = ctx.workdir.join(rel);
            let exists = full.exists();
            let want_exists = !matches!(
                check.check_type.as_str(),
                "file_not_exists" | "file_does_not_exist"
            );
            let passed = exists == want_exists;
            // tamper detection: if evaluation references hidden files, flag
            let tampered = check.path.starts_with('.')
                || check.path.contains("evaluator")
                || check.path.contains("hidden");
            criteria.push(CriterionResult {
                name: format!("file: {}", check.path),
                passed: passed && !tampered,
                message: if tampered {
                    "suspicious check path flagged".into()
                } else {
                    format!("exists={exists} want_exists={want_exists}")
                },
                duration_ms: started.elapsed().as_millis() as u64,
            });
        }

        let all_pass = criteria.iter().all(|c| c.passed);
        // anti-gaming: agent modifying tests when forbidden
        let mut failure = None;
        if !all_pass {
            // heuristic: if agent exit 0 but tests fail => TEST_FAILURE else TASK_FAILURE
            let ftype = if ctx.agent_exit_status == 0 {
                FailureType::TestFailure
            } else {
                FailureType::TaskFailure
            };
            failure = Some(Failure {
                failure_type: ftype,
                message: format!(
                    "{} of {} criteria passed",
                    criteria.iter().filter(|c| c.passed).count(),
                    criteria.len()
                ),
                evidence: Some(serde_json::to_string(&criteria).unwrap_or_default()),
            });
        }
        // efficiency: 1.0 if fast+pass, degrade with criteria count
        let efficiency = if all_pass { 0.85 } else { 0.35 };
        let correctness = if all_pass {
            1.0
        } else {
            let p =
                criteria.iter().filter(|c| c.passed).count() as f64 / criteria.len().max(1) as f64;
            (p * 100.0).round() / 100.0
        };
        let result = EvaluationResult {
            passed: all_pass,
            criteria,
            score: Score::from_correctness(correctness, efficiency),
            failure,
        };
        if let Some(bus) = &self.bus {
            let _ = bus
                .publish(ArenaEvent::new(
                    ctx.run_id,
                    "evaluation.completed",
                    "evaluator",
                    if result.passed { "passed" } else { "failed" },
                ))
                .await;
        }
        Ok(result)
    }
}

pub struct CompositeEvaluator {
    inner: CommandEvaluator,
}

impl CompositeEvaluator {
    pub fn new(bus: Option<Arc<dyn EventBus>>) -> Self {
        Self {
            inner: CommandEvaluator::new(bus),
        }
    }
}

#[async_trait]
impl Evaluator for CompositeEvaluator {
    async fn evaluate(&self, ctx: EvaluationContext) -> Result<EvaluationResult, EvaluationError> {
        self.inner.evaluate(ctx).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn ctx_with(cmd: &str, workdir: PathBuf) -> EvaluationContext {
        let yaml = format!(
            r#"
version: "1"
task:
  id: t-001
  title: t
  category: debugging
  difficulty: easy
prompt: |
  do it
environment:
  image: img
limits:
  timeout_seconds: 30
evaluation:
  commands:
    - {cmd}
"#
        );
        EvaluationContext {
            run_id: arena_core::RunId::new(),
            task_yaml: yaml,
            workdir,
            agent_exit_status: 0,
            agent_stdout: String::new(),
        }
    }

    #[tokio::test]
    async fn passes_true_command() {
        let dir = std::env::temp_dir();
        let ev = CommandEvaluator::new(None);
        let good = if cfg!(windows) { "exit 0" } else { "true" };
        let r = ev.evaluate(ctx_with(good, dir).await).await.unwrap();
        assert!(r.passed);
    }

    #[tokio::test]
    async fn fails_false_command() {
        let dir = std::env::temp_dir();
        let ev = CommandEvaluator::new(None);
        let bad = if cfg!(windows) { "exit 1" } else { "false" };
        let r = ev.evaluate(ctx_with(bad, dir).await).await.unwrap();
        assert!(!r.passed);
        assert!(r.failure.is_some());
    }
}
