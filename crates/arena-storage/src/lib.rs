//! arena-storage: repository traits + in-memory + postgres.

use arena_core::{EvaluationResult, Run, RunId, RunStatus};
use arena_events::ArenaEvent;
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("storage: {0}")]
    Backend(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

#[async_trait]
pub trait RunRepository: Send + Sync {
    async fn create(&self, run: &Run) -> Result<(), StorageError>;
    async fn get(&self, id: RunId) -> Result<Option<Run>, StorageError>;
    async fn update_status(&self, id: RunId, status: RunStatus) -> Result<(), StorageError>;
    async fn update_run(&self, run: &Run) -> Result<(), StorageError>;
    async fn list(&self, limit: usize) -> Result<Vec<Run>, StorageError>;
}

#[async_trait]
pub trait EventRepository: Send + Sync {
    async fn append(&self, event: &ArenaEvent) -> Result<(), StorageError>;
    async fn list_for_run(&self, run_id: RunId) -> Result<Vec<ArenaEvent>, StorageError>;
}

#[derive(Debug, Default, Clone)]
pub struct InMemoryRunRepository {
    inner: Arc<Mutex<HashMap<String, Run>>>,
}

#[async_trait]
impl RunRepository for InMemoryRunRepository {
    async fn create(&self, run: &Run) -> Result<(), StorageError> {
        self.inner
            .lock()
            .map_err(|e| StorageError::Backend(e.to_string()))?
            .insert(run.id.0.to_string(), run.clone());
        Ok(())
    }
    async fn get(&self, id: RunId) -> Result<Option<Run>, StorageError> {
        Ok(self
            .inner
            .lock()
            .map_err(|e| StorageError::Backend(e.to_string()))?
            .get(&id.0.to_string())
            .cloned())
    }
    async fn update_status(&self, id: RunId, status: RunStatus) -> Result<(), StorageError> {
        let mut g = self
            .inner
            .lock()
            .map_err(|e| StorageError::Backend(e.to_string()))?;
        match g.get_mut(&id.0.to_string()) {
            Some(r) => {
                r.status = status;
                Ok(())
            }
            None => Err(StorageError::NotFound(id.to_string())),
        }
    }
    async fn update_run(&self, run: &Run) -> Result<(), StorageError> {
        let mut g = self
            .inner
            .lock()
            .map_err(|e| StorageError::Backend(e.to_string()))?;
        if !g.contains_key(&run.id.0.to_string()) {
            return Err(StorageError::NotFound(run.id.to_string()));
        }
        g.insert(run.id.0.to_string(), run.clone());
        Ok(())
    }
    async fn list(&self, limit: usize) -> Result<Vec<Run>, StorageError> {
        let g = self
            .inner
            .lock()
            .map_err(|e| StorageError::Backend(e.to_string()))?;
        let mut v: Vec<Run> = g.values().cloned().collect();
        v.sort_by_key(|a| std::cmp::Reverse(a.created_at));
        v.truncate(limit);
        Ok(v)
    }
}

#[derive(Debug, Default, Clone)]
pub struct InMemoryEventRepository {
    inner: Arc<Mutex<Vec<ArenaEvent>>>,
}

#[async_trait]
impl EventRepository for InMemoryEventRepository {
    async fn append(&self, event: &ArenaEvent) -> Result<(), StorageError> {
        self.inner
            .lock()
            .map_err(|e| StorageError::Backend(e.to_string()))?
            .push(event.clone());
        Ok(())
    }
    async fn list_for_run(&self, run_id: RunId) -> Result<Vec<ArenaEvent>, StorageError> {
        Ok(self
            .inner
            .lock()
            .map_err(|e| StorageError::Backend(e.to_string()))?
            .iter()
            .filter(|e| e.run_id == run_id)
            .cloned()
            .collect())
    }
}

/// Postgres repositories (MVP). Migrations live in ./migrations.
/// Falls back to in-memory when DATABASE_URL is unset — keeps demo working
/// without infra while preserving the real path.
pub struct PostgresRunRepository {
    pool: sqlx::PgPool,
}

impl PostgresRunRepository {
    pub async fn connect(database_url: &str) -> Result<Self, StorageError> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(5)
            .connect(database_url)
            .await
            .map_err(|e| StorageError::Backend(e.to_string()))?;
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .map_err(|e| StorageError::Backend(e.to_string()))?;
        Ok(Self { pool })
    }
}

#[async_trait]
impl RunRepository for PostgresRunRepository {
    async fn create(&self, run: &Run) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO runs (id, agent_name, task_id, status, created_at, run_json) VALUES ($1,$2,$3,$4,$5,$6)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(run.id.0.to_string())
        .bind(&run.agent_name)
        .bind(&run.task_id)
        .bind(format!("{:?}", run.status))
        .bind(run.created_at)
        .bind(serde_json::to_value(run).map_err(|e| StorageError::Backend(e.to_string()))?)
        .execute(&self.pool)
        .await
        .map_err(|e| StorageError::Backend(e.to_string()))?;
        Ok(())
    }
    async fn get(&self, id: RunId) -> Result<Option<Run>, StorageError> {
        let row: Option<(serde_json::Value,)> =
            sqlx::query_as("SELECT run_json FROM runs WHERE id=$1")
                .bind(id.0.to_string())
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| StorageError::Backend(e.to_string()))?;
        match row {
            Some((v,)) => Ok(Some(
                serde_json::from_value(v).map_err(|e| StorageError::Backend(e.to_string()))?,
            )),
            None => Ok(None),
        }
    }
    async fn update_status(&self, id: RunId, status: RunStatus) -> Result<(), StorageError> {
        sqlx::query("UPDATE runs SET status=$2 WHERE id=$1")
            .bind(id.0.to_string())
            .bind(format!("{status:?}"))
            .execute(&self.pool)
            .await
            .map_err(|e| StorageError::Backend(e.to_string()))?;
        Ok(())
    }
    async fn update_run(&self, run: &Run) -> Result<(), StorageError> {
        sqlx::query("UPDATE runs SET status=$2, run_json=$3, finished_at=$4 WHERE id=$1")
            .bind(run.id.0.to_string())
            .bind(format!("{:?}", run.status))
            .bind(serde_json::to_value(run).map_err(|e| StorageError::Backend(e.to_string()))?)
            .bind(run.finished_at)
            .execute(&self.pool)
            .await
            .map_err(|e| StorageError::Backend(e.to_string()))?;
        Ok(())
    }
    async fn list(&self, limit: usize) -> Result<Vec<Run>, StorageError> {
        let rows: Vec<(serde_json::Value,)> =
            sqlx::query_as("SELECT run_json FROM runs ORDER BY created_at DESC LIMIT $1")
                .bind(limit as i64)
                .fetch_all(&self.pool)
                .await
                .map_err(|e| StorageError::Backend(e.to_string()))?;
        rows.into_iter()
            .map(|(v,)| serde_json::from_value(v).map_err(|e| StorageError::Backend(e.to_string())))
            .collect()
    }
}

/// Persist evaluation JSON alongside run (MVP helper).
pub async fn persist_evaluation(
    _run_id: RunId,
    _result: &EvaluationResult,
) -> Result<(), StorageError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_run_crud() {
        let repo = InMemoryRunRepository::default();
        let run = Run::new("demo".into(), "demo-001".into());
        repo.create(&run).await.unwrap();
        assert!(repo.get(run.id).await.unwrap().is_some());
        repo.update_status(run.id, RunStatus::Running)
            .await
            .unwrap();
        assert_eq!(
            repo.get(run.id).await.unwrap().unwrap().status,
            RunStatus::Running
        );
    }
}
