//! arena-core: pure domain layer.
//! Must not depend on storage, docker, http, cli, web.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ---------- Strong newtypes ----------

macro_rules! newtype_uuid {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub struct $name(pub Uuid);
        #[allow(clippy::new_without_default)]
        impl $name {
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }
            pub fn from_uuid(id: Uuid) -> Self {
                Self(id)
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }
        impl std::str::FromStr for $name {
            type Err = uuid::Error;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Ok(Self(s.parse()?))
            }
        }
    };
}

newtype_uuid!(AgentId);
newtype_uuid!(TaskId);
newtype_uuid!(RunId);
newtype_uuid!(EnvironmentId);
newtype_uuid!(ArtifactId);
newtype_uuid!(EventId);
newtype_uuid!(BenchmarkId);
newtype_uuid!(ExperimentId);

// ---------- Agents ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentAdapterType {
    Cli,
    OpenAiCompatible,
    Demo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentCapabilities {
    pub tools: Vec<String>,
    pub max_timeout_seconds: u64,
    pub supports_cancel: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: AgentId,
    pub name: String,
    pub adapter: AgentAdapterType,
    pub version: String,
    pub capabilities: AgentCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentVersion {
    pub agent_id: AgentId,
    pub version: String,
    pub created_at: DateTime<Utc>,
}

// ---------- Tasks ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskCategory {
    Debugging,
    Coding,
    Security,
    Devops,
    Data,
    Other(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TaskConstraints {
    #[serde(default = "default_true")]
    pub modify_tests: bool,
    #[serde(default)]
    pub add_dependencies: bool,
    #[serde(default)]
    pub allowed_paths: Vec<String>,
    #[serde(default)]
    pub denied_paths: Vec<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskLimits {
    pub timeout_seconds: u64,
    pub max_tokens: Option<u64>,
    pub max_cost_usd: Option<f64>,
}

impl Default for TaskLimits {
    fn default() -> Self {
        Self {
            timeout_seconds: 300,
            max_tokens: None,
            max_cost_usd: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileCheck {
    #[serde(rename = "type")]
    pub check_type: String,
    pub path: String,
    #[serde(default)]
    pub must_exist: Option<bool>,
    #[serde(default)]
    pub content_contains: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskEvaluationSpec {
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default)]
    pub checks: Vec<FileCheck>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub category: TaskCategory,
    pub difficulty: Difficulty,
    pub prompt: String,
    pub environment_image: String,
    pub constraints: TaskConstraints,
    pub limits: TaskLimits,
    pub evaluation: TaskEvaluationSpec,
    pub version: String,
}

// ---------- Environment ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceLimits {
    pub cpus: Option<f64>,
    pub memory_mb: Option<u64>,
    pub timeout_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetworkPolicy {
    Disabled,
    Restricted,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SandboxId(pub Uuid);

impl SandboxId {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl std::fmt::Display for SandboxId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ---------- Runs ----------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
    Timeout,
    Invalid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunLimits {
    pub timeout_seconds: u64,
    pub max_tokens: Option<u64>,
    pub max_cost_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReproducibilityManifest {
    pub agent_id: String,
    pub agent_version: String,
    pub task_id: String,
    pub task_version: String,
    pub environment_image: String,
    pub environment_digest: Option<String>,
    pub evaluator_version: String,
    pub runtime_version: String,
    pub prompt_hash: String,
    pub config_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub id: RunId,
    pub agent_name: String,
    pub task_id: String,
    pub status: RunStatus,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub score: Option<Score>,
    pub failure: Option<Failure>,
    pub manifest: Option<ReproducibilityManifest>,
    pub wall_time_ms: Option<u64>,
    pub exit_status: Option<i32>,
    pub token_usage: Option<u64>,
    pub cost_usd: Option<f64>,
}

impl Run {
    pub fn new(agent_name: String, task_id: String) -> Self {
        Self {
            id: RunId::new(),
            agent_name,
            task_id,
            status: RunStatus::Queued,
            created_at: Utc::now(),
            started_at: None,
            finished_at: None,
            score: None,
            failure: None,
            manifest: None,
            wall_time_ms: None,
            exit_status: None,
            token_usage: None,
            cost_usd: None,
        }
    }
}

// ---------- Scoring ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub correctness: f64,
    pub reliability: f64,
    pub recovery: f64,
    pub safety: f64,
    pub efficiency: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Score {
    pub composite: f64,
    pub breakdown: ScoreBreakdown,
}

impl Score {
    pub fn from_correctness(correctness: f64, efficiency: f64) -> Self {
        let breakdown = ScoreBreakdown {
            correctness,
            reliability: correctness,
            recovery: correctness,
            safety: 1.0,
            efficiency,
        };
        let composite =
            0.6 * correctness + 0.15 * breakdown.reliability + 0.1 * efficiency + 0.15 * 1.0;
        Self {
            composite: (composite * 1000.0).round() / 1000.0,
            breakdown,
        }
    }

    pub fn passed(&self) -> bool {
        self.breakdown.correctness >= 0.5
    }
}

// ---------- Failures ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FailureType {
    TaskFailure,
    TestFailure,
    ToolFailure,
    EnvironmentFailure,
    Timeout,
    TokenLimit,
    CostLimit,
    LoopDetected,
    SecurityViolation,
    NetworkViolation,
    PermissionDenied,
    Regression,
    PartialCompletion,
    RecoveryFailure,
    InvalidRun,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Failure {
    pub failure_type: FailureType,
    pub message: String,
    pub evidence: Option<String>,
}

// ---------- Evaluation ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CriterionResult {
    pub name: String,
    pub passed: bool,
    pub message: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationResult {
    pub passed: bool,
    pub criteria: Vec<CriterionResult>,
    pub score: Score,
    pub failure: Option<Failure>,
}

// ---------- Artifacts ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactType {
    Trajectory,
    Evaluation,
    Diff,
    Logs,
    Report,
    File,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artifact {
    pub id: ArtifactId,
    pub run_id: RunId,
    pub artifact_type: ArtifactType,
    pub name: String,
    pub uri: String,
    pub created_at: DateTime<Utc>,
}

// ---------- Errors ----------

#[derive(Debug, thiserror::Error)]
pub enum ArenaError {
    #[error("validation error: {0}")]
    Validation(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("execution error: {0}")]
    Execution(String),
    #[error("timeout")]
    Timeout,
    #[error("cancelled")]
    Cancelled,
    #[error("storage error: {0}")]
    Storage(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub fn prompt_hash(prompt: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    prompt.hash(&mut h);
    format!("{:016x}", h.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_pass_threshold() {
        let s = Score::from_correctness(1.0, 0.8);
        assert!(s.passed());
        assert!((s.composite - 0.93).abs() < 0.05);
    }

    #[test]
    fn newtypes_unique() {
        assert_ne!(RunId::new().0, RunId::new().0);
    }
}
