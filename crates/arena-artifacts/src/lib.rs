//! arena-artifacts: S3-compatible abstraction, local FS for MVP demo.

use arena_core::{Artifact, ArtifactId, ArtifactType, RunId};
use async_trait::async_trait;
use chrono::Utc;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ArtifactError {
    #[error("store failed: {0}")]
    Store(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

#[async_trait]
pub trait ArtifactStore: Send + Sync {
    async fn put(
        &self,
        run_id: RunId,
        artifact_type: ArtifactType,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<Artifact, ArtifactError>;
    async fn get(&self, run_id: RunId, name: &str) -> Result<Vec<u8>, ArtifactError>;
    async fn list(&self, run_id: RunId) -> Result<Vec<Artifact>, ArtifactError>;
}

/// Local filesystem store: ./artifacts/<run-id>/<name>.
/// Production swaps to MinIO via object_store without changing callers.
#[derive(Debug, Clone)]
pub struct LocalArtifactStore {
    root: PathBuf,
}

impl LocalArtifactStore {
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_path_buf(),
        }
    }

    fn run_dir(&self, run_id: RunId) -> PathBuf {
        self.root.join(run_id.0.to_string())
    }

    fn safe_name(name: &str) -> Result<String, ArtifactError> {
        if name.contains("..") || name.contains('/') || name.contains('\\') {
            return Err(ArtifactError::Store(format!(
                "unsafe artifact name: {name}"
            )));
        }
        if name.is_empty() || name.len() > 128 {
            return Err(ArtifactError::Store("bad artifact name".into()));
        }
        Ok(name.to_string())
    }
}

#[async_trait]
impl ArtifactStore for LocalArtifactStore {
    async fn put(
        &self,
        run_id: RunId,
        artifact_type: ArtifactType,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<Artifact, ArtifactError> {
        let safe = Self::safe_name(name)?;
        if bytes.len() > 64 * 1024 * 1024 {
            return Err(ArtifactError::Store("artifact too large".into()));
        }
        let dir = self.run_dir(run_id);
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| ArtifactError::Store(e.to_string()))?;
        let path = dir.join(&safe);
        tokio::fs::write(&path, &bytes)
            .await
            .map_err(|e| ArtifactError::Store(e.to_string()))?;
        Ok(Artifact {
            id: ArtifactId::new(),
            run_id,
            artifact_type,
            name: safe,
            uri: format!("file://{}", path.display()),
            created_at: Utc::now(),
        })
    }

    async fn get(&self, run_id: RunId, name: &str) -> Result<Vec<u8>, ArtifactError> {
        let safe = Self::safe_name(name)?;
        let path = self.run_dir(run_id).join(&safe);
        tokio::fs::read(&path)
            .await
            .map_err(|_| ArtifactError::NotFound(name.to_string()))
    }

    async fn list(&self, run_id: RunId) -> Result<Vec<Artifact>, ArtifactError> {
        let dir = self.run_dir(run_id);
        let mut out = vec![];
        let mut rd = match tokio::fs::read_dir(&dir).await {
            Ok(r) => r,
            Err(_) => return Ok(vec![]),
        };
        while let Ok(Some(entry)) = rd.next_entry().await {
            if let Ok(name) = entry.file_name().into_string() {
                out.push(Artifact {
                    id: ArtifactId::new(),
                    run_id,
                    artifact_type: ArtifactType::File,
                    name: name.clone(),
                    uri: format!("file://{}", entry.path().display()),
                    created_at: Utc::now(),
                });
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_roundtrip() {
        let dir = std::env::temp_dir().join(format!("arena-test-{}", Uuid::new_v4()));
        let store = LocalArtifactStore::new(&dir);
        let run = RunId::new();
        store
            .put(
                run,
                ArtifactType::Evaluation,
                "evaluation.json",
                b"{}".to_vec(),
            )
            .await
            .unwrap();
        let got = store.get(run, "evaluation.json").await.unwrap();
        assert_eq!(got, b"{}");
        assert!(store
            .put(run, ArtifactType::File, "../evil", b"x".to_vec())
            .await
            .is_err());
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    use uuid::Uuid;
}
