//! arena-task: YAML parsing + validation. Never executes tasks.

use arena_core::{
    Difficulty, FileCheck, Task, TaskCategory, TaskConstraints, TaskEvaluationSpec, TaskLimits,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum TaskError {
    #[error("yaml parse error: {0}")]
    Parse(String),
    #[error("validation error: {0}")]
    Validation(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawTaskFile {
    #[serde(default = "default_version")]
    version: String,
    task: RawTask,
    #[serde(default)]
    environment: RawEnv,
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    constraints: Option<RawConstraints>,
    #[serde(default)]
    limits: Option<RawLimits>,
    #[serde(default)]
    evaluation: Option<RawEval>,
}

fn default_version() -> String {
    "1".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawTask {
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default = "default_category")]
    category: String,
    #[serde(default = "default_difficulty")]
    difficulty: String,
    #[serde(default)]
    prompt: Option<String>,
}

fn default_category() -> String {
    "debugging".to_string()
}
fn default_difficulty() -> String {
    "easy".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RawEnv {
    #[serde(default)]
    image: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RawConstraints {
    #[serde(default)]
    modify_tests: Option<bool>,
    #[serde(default)]
    add_dependencies: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RawLimits {
    #[serde(default = "default_timeout")]
    timeout_seconds: u64,
    #[serde(default)]
    max_tokens: Option<u64>,
    #[serde(default)]
    max_cost_usd: Option<f64>,
}

fn default_timeout() -> u64 {
    300
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RawEval {
    #[serde(default)]
    commands: Vec<String>,
    #[serde(default)]
    checks: Vec<RawCheck>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RawCheck {
    #[serde(rename = "type")]
    check_type: String,
    path: String,
}

pub fn parse_task_yaml(content: &str) -> Result<Task, TaskError> {
    if content.len() > 256 * 1024 {
        return Err(TaskError::Validation("task file too large (>256KB)".into()));
    }
    let raw: RawTaskFile =
        serde_yaml::from_str(content).map_err(|e| TaskError::Parse(e.to_string()))?;
    validate_raw(&raw)?;
    Ok(normalize(raw))
}

pub fn validate_task_yaml(content: &str) -> Result<Task, TaskError> {
    parse_task_yaml(content)
}

fn validate_raw(raw: &RawTaskFile) -> Result<(), TaskError> {
    if raw.task.id.trim().is_empty() {
        return Err(TaskError::Validation("task.id is required".into()));
    }
    if raw.task.id.len() > 128 {
        return Err(TaskError::Validation("task.id too long".into()));
    }
    // path traversal / injection checks
    for bad in ["..", "~", "$(", "`", ";", "&&", "||"] {
        if raw.task.id.contains(bad) {
            return Err(TaskError::Validation(format!(
                "task.id contains forbidden sequence: {bad}"
            )));
        }
    }
    if raw.environment.image.trim().is_empty() {
        return Err(TaskError::Validation(
            "environment.image is required".into(),
        ));
    }
    let prompt = raw
        .prompt
        .clone()
        .or(raw.task.prompt.clone())
        .unwrap_or_default();
    if prompt.trim().is_empty() {
        return Err(TaskError::Validation("prompt is required".into()));
    }
    if prompt.len() > 64 * 1024 {
        return Err(TaskError::Validation("prompt too large".into()));
    }
    let timeout = raw
        .limits
        .as_ref()
        .map(|l| l.timeout_seconds)
        .unwrap_or(300);
    if timeout == 0 || timeout > 7200 {
        return Err(TaskError::Validation(
            "limits.timeout_seconds must be 1..=7200".into(),
        ));
    }
    if let Some(eval) = &raw.evaluation {
        if eval.commands.len() > 32 {
            return Err(TaskError::Validation("too many evaluation commands".into()));
        }
        for c in &eval.commands {
            if c.trim().is_empty() {
                return Err(TaskError::Validation("empty evaluation command".into()));
            }
            // block obviously dangerous patterns in task-defined eval
            for pat in ["rm -rf /", "mkfs", ":(){:|:&};:"] {
                if c.contains(pat) {
                    return Err(TaskError::Validation(format!(
                        "evaluation command contains forbidden pattern: {pat}"
                    )));
                }
            }
        }
        for ch in &eval.checks {
            if ch.path.contains("..") {
                return Err(TaskError::Validation(format!(
                    "check path traversal denied: {}",
                    ch.path
                )));
            }
            if ch.path.starts_with('/') || ch.path.starts_with('\\') {
                return Err(TaskError::Validation(format!(
                    "check path must be relative: {}",
                    ch.path
                )));
            }
        }
    }
    Ok(())
}

fn normalize(raw: RawTaskFile) -> Task {
    let category = match raw.task.category.to_lowercase().as_str() {
        "debugging" => TaskCategory::Debugging,
        "coding" => TaskCategory::Coding,
        "security" => TaskCategory::Security,
        "devops" => TaskCategory::Devops,
        "data" => TaskCategory::Data,
        other => TaskCategory::Other(other.to_string()),
    };
    let difficulty = match raw.task.difficulty.to_lowercase().as_str() {
        "easy" => Difficulty::Easy,
        "medium" => Difficulty::Medium,
        "hard" => Difficulty::Hard,
        _ => Difficulty::Easy,
    };
    let prompt = raw
        .prompt
        .clone()
        .or(raw.task.prompt.clone())
        .unwrap_or_default();
    let eval = raw.evaluation.clone().unwrap_or_default();
    Task {
        id: raw.task.id.clone(),
        title: if raw.task.title.is_empty() {
            raw.task.id.clone()
        } else {
            raw.task.title.clone()
        },
        category,
        difficulty,
        prompt,
        environment_image: raw.environment.image.clone(),
        constraints: TaskConstraints {
            modify_tests: raw
                .constraints
                .as_ref()
                .and_then(|c| c.modify_tests)
                .unwrap_or(false),
            add_dependencies: raw
                .constraints
                .as_ref()
                .and_then(|c| c.add_dependencies)
                .unwrap_or(false),
            allowed_paths: vec![],
            denied_paths: vec![],
        },
        limits: TaskLimits {
            timeout_seconds: raw
                .limits
                .as_ref()
                .map(|l| l.timeout_seconds)
                .unwrap_or(300),
            max_tokens: raw.limits.as_ref().and_then(|l| l.max_tokens),
            max_cost_usd: raw.limits.as_ref().and_then(|l| l.max_cost_usd),
        },
        evaluation: TaskEvaluationSpec {
            commands: eval.commands.clone(),
            checks: eval
                .checks
                .iter()
                .map(|c| FileCheck {
                    check_type: c.check_type.clone(),
                    path: c.path.clone(),
                    must_exist: None,
                    content_contains: None,
                })
                .collect(),
        },
        version: raw.version.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"
version: "1"
task:
  id: demo-001
  title: Fix broken function
  category: debugging
  difficulty: easy
  prompt: |
    Find and fix the bug.
environment:
  image: agentarena/demo-python:latest
prompt: |
  Find and fix the bug in src/math_utils.py.
limits:
  timeout_seconds: 300
evaluation:
  commands:
    - pytest -q
  checks:
    - type: file_exists
      path: app/security.py
"#;

    #[test]
    fn parses_valid() {
        let t = parse_task_yaml(VALID).unwrap();
        assert_eq!(t.id, "demo-001");
        assert_eq!(t.limits.timeout_seconds, 300);
        assert_eq!(t.evaluation.commands.len(), 1);
    }

    #[test]
    fn rejects_traversal() {
        let bad = VALID.replace("demo-001", "../evil");
        assert!(parse_task_yaml(&bad).is_err());
    }

    #[test]
    fn rejects_missing_image() {
        let bad = VALID.replace("agentarena/demo-python:latest", "");
        assert!(parse_task_yaml(&bad).is_err());
    }

    #[test]
    fn rejects_absolute_check_path() {
        let bad = VALID.replace("app/security.py", "/etc/passwd");
        assert!(parse_task_yaml(&bad).is_err());
    }
}
