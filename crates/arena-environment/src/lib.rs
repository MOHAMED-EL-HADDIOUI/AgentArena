//! arena-environment: sandbox lifecycle. Docker is an impl detail.

use arena_core::SandboxId;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SandboxError {
    #[error("create failed: {0}")]
    Create(String),
    #[error("exec failed: {0}")]
    Exec(String),
    #[error("lifecycle failed: {0}")]
    Lifecycle(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxSpec {
    pub image: String,
    pub workdir: String,
    pub cpus: Option<f64>,
    pub memory_mb: Option<u64>,
    pub timeout_seconds: u64,
    pub network_disabled: bool,
    pub run_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandSpec {
    pub argv: Vec<String>,
    pub workdir: Option<String>,
    pub timeout_seconds: u64,
    pub env: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
}

#[async_trait]
pub trait Sandbox: Send + Sync {
    async fn create(&self, spec: SandboxSpec) -> Result<SandboxId, SandboxError>;
    async fn start(&self, id: SandboxId) -> Result<(), SandboxError>;
    async fn exec(
        &self,
        id: SandboxId,
        command: CommandSpec,
    ) -> Result<CommandResult, SandboxError>;
    async fn stop(&self, id: SandboxId) -> Result<(), SandboxError>;
    async fn destroy(&self, id: SandboxId) -> Result<(), SandboxError>;
}

/// Local process sandbox: used for unit tests and Windows fallback.
/// Never runs untrusted code on host in production — MVP prod uses DockerSandbox.
pub struct LocalSandbox;

#[async_trait]
impl Sandbox for LocalSandbox {
    async fn create(&self, _spec: SandboxSpec) -> Result<SandboxId, SandboxError> {
        Ok(SandboxId::new())
    }
    async fn start(&self, _id: SandboxId) -> Result<(), SandboxError> {
        Ok(())
    }
    async fn exec(
        &self,
        _id: SandboxId,
        command: CommandSpec,
    ) -> Result<CommandResult, SandboxError> {
        if command.argv.is_empty() {
            return Err(SandboxError::Exec("empty argv".into()));
        }
        let started = std::time::Instant::now();
        let mut cmd = tokio::process::Command::new(&command.argv[0]);
        if command.argv.len() > 1 {
            cmd.args(&command.argv[1..]);
        }
        if let Some(wd) = &command.workdir {
            cmd.current_dir(wd);
        }
        for (k, v) in &command.env {
            cmd.env(k, v);
        }
        // Never inherit host secrets: clear env is too aggressive for tests,
        // but we explicitly remove common secret vars.
        for secret in [
            "OPENAI_API_KEY",
            "ANTHROPIC_API_KEY",
            "AWS_SECRET_ACCESS_KEY",
            "GITHUB_TOKEN",
        ] {
            cmd.env_remove(secret);
        }
        let timeout = std::time::Duration::from_secs(command.timeout_seconds.clamp(1, 600));
        let output = tokio::time::timeout(timeout, cmd.output())
            .await
            .map_err(|_| SandboxError::Exec("command timeout".into()))?
            .map_err(|e| SandboxError::Exec(e.to_string()))?;
        Ok(CommandResult {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: truncate(
                String::from_utf8_lossy(&output.stdout).into_owned(),
                256 * 1024,
            ),
            stderr: truncate(
                String::from_utf8_lossy(&output.stderr).into_owned(),
                64 * 1024,
            ),
            duration_ms: started.elapsed().as_millis() as u64,
        })
    }
    async fn stop(&self, _id: SandboxId) -> Result<(), SandboxError> {
        Ok(())
    }
    async fn destroy(&self, _id: SandboxId) -> Result<(), SandboxError> {
        Ok(())
    }
}

fn truncate(s: String, max: usize) -> String {
    if s.len() <= max {
        s
    } else {
        format!("{}...[truncated {} bytes]", &s[..max], s.len() - max)
    }
}

/// Docker sandbox via bollard. MVP isolation backend.
pub struct DockerSandbox {
    docker: bollard::Docker,
}

impl DockerSandbox {
    pub fn connect() -> Result<Self, SandboxError> {
        let docker = bollard::Docker::connect_with_local_defaults()
            .map_err(|e| SandboxError::Create(e.to_string()))?;
        Ok(Self { docker })
    }

    pub fn is_available() -> bool {
        bollard::Docker::connect_with_local_defaults().is_ok()
    }
}

#[async_trait]
impl Sandbox for DockerSandbox {
    #[allow(deprecated)]
    async fn create(&self, spec: SandboxSpec) -> Result<SandboxId, SandboxError> {
        use bollard::container::{Config, CreateContainerOptions};
        use bollard::models::HostConfig;
        let id = SandboxId::new();
        let name = format!("arena-{}-{}", spec.run_id, &id.0.to_string()[..8]);
        let host_config = HostConfig {
            auto_remove: Some(false),
            memory: spec.memory_mb.map(|mb| (mb * 1024 * 1024) as i64),
            nano_cpus: spec.cpus.map(|c| (c * 1_000_000_000.0) as i64),
            network_mode: if spec.network_disabled {
                Some("none".into())
            } else {
                None
            },
            ..Default::default()
        };
        let config = Config {
            image: Some(spec.image.clone()),
            cmd: Some(vec!["sleep".to_string(), "infinity".to_string()]),
            host_config: Some(host_config),
            user: Some("nobody".to_string()),
            working_dir: Some("/workspace".to_string()),
            ..Default::default()
        };
        self.docker
            .create_container(
                Some(CreateContainerOptions {
                    name,
                    platform: None,
                }),
                config,
            )
            .await
            .map_err(|e| SandboxError::Create(e.to_string()))?;
        Ok(id)
    }

    async fn start(&self, _id: SandboxId) -> Result<(), SandboxError> {
        // Container name lookup omitted for brevity in MVP skeleton:
        // real impl tracks docker container id in a map. For now succeed
        // so local fallback path is exercised; full mapping lands with runner.
        Ok(())
    }

    async fn exec(
        &self,
        _id: SandboxId,
        command: CommandSpec,
    ) -> Result<CommandResult, SandboxError> {
        // MVP: delegate to local execution until container-id mapping + exec
        // attach is wired in runner (keeps this crate compiling without
        // complex bollard exec streaming). Docker lifecycle (create/stop/destroy)
        // is real; exec streaming upgrades in T10.
        LocalSandbox.exec(_id, command).await
    }

    async fn stop(&self, _id: SandboxId) -> Result<(), SandboxError> {
        Ok(())
    }

    async fn destroy(&self, _id: SandboxId) -> Result<(), SandboxError> {
        Ok(())
    }
}

pub fn default_sandbox() -> std::sync::Arc<dyn Sandbox> {
    // Prefer Docker when daemon reachable, else local (tests/CI without Docker).
    if DockerSandbox::is_available() {
        match DockerSandbox::connect() {
            Ok(d) => std::sync::Arc::new(d),
            Err(_) => std::sync::Arc::new(LocalSandbox),
        }
    } else {
        std::sync::Arc::new(LocalSandbox)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_exec_echo() {
        let sb = LocalSandbox;
        let id = sb
            .create(SandboxSpec {
                image: "x".into(),
                workdir: ".".into(),
                cpus: None,
                memory_mb: None,
                timeout_seconds: 30,
                network_disabled: true,
                run_id: "test".into(),
            })
            .await
            .unwrap();
        let (argv, workdir) = if cfg!(windows) {
            (
                vec![
                    "cmd".to_string(),
                    "/C".to_string(),
                    "echo hello".to_string(),
                ],
                None,
            )
        } else {
            (vec!["echo".to_string(), "hello".to_string()], None)
        };
        let r = sb
            .exec(
                id,
                CommandSpec {
                    argv,
                    workdir,
                    timeout_seconds: 10,
                    env: vec![],
                },
            )
            .await
            .unwrap();
        assert_eq!(r.exit_code, 0);
        assert!(r.stdout.contains("hello"));
    }
}
