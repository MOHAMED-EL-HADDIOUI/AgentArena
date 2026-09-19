//! arena-events: append-only event model + buses.

use arena_core::{EventId, RunId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EventBusError {
    #[error("publish failed: {0}")]
    Publish(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ArenaEvent {
    pub event_id: EventId,
    pub run_id: RunId,
    pub timestamp: DateTime<Utc>,
    #[serde(rename = "type")]
    pub event_type: String,
    #[serde(default)]
    pub actor: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub tool: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub metadata: serde_json::Value,
}

impl ArenaEvent {
    pub fn new(run_id: RunId, event_type: &str, actor: &str, message: &str) -> Self {
        Self {
            event_id: EventId::new(),
            run_id,
            timestamp: Utc::now(),
            event_type: event_type.to_string(),
            actor: actor.to_string(),
            message: message.to_string(),
            tool: None,
            status: None,
            duration_ms: None,
            metadata: serde_json::Value::Null,
        }
    }

    pub fn with_tool(mut self, tool: &str) -> Self {
        self.tool = Some(tool.to_string());
        self
    }

    pub fn with_status(mut self, status: &str) -> Self {
        self.status = Some(status.to_string());
        self
    }

    pub fn with_duration(mut self, ms: u64) -> Self {
        self.duration_ms = Some(ms);
        self
    }
}

/// Append-only event bus.
#[async_trait]
pub trait EventBus: Send + Sync {
    async fn publish(&self, event: ArenaEvent) -> Result<(), EventBusError>;
    async fn list(&self, run_id: RunId) -> Result<Vec<ArenaEvent>, EventBusError>;
}

/// In-memory bus for tests and local demo.
#[derive(Debug, Default, Clone)]
pub struct MemoryEventBus {
    inner: Arc<Mutex<Vec<ArenaEvent>>>,
}

#[async_trait]
impl EventBus for MemoryEventBus {
    async fn publish(&self, event: ArenaEvent) -> Result<(), EventBusError> {
        self.inner
            .lock()
            .map_err(|e| EventBusError::Publish(e.to_string()))?
            .push(event);
        Ok(())
    }

    async fn list(&self, run_id: RunId) -> Result<Vec<ArenaEvent>, EventBusError> {
        let guard = self
            .inner
            .lock()
            .map_err(|e| EventBusError::Publish(e.to_string()))?;
        Ok(guard
            .iter()
            .filter(|e| e.run_id == run_id)
            .cloned()
            .collect())
    }
}

/// Redis Streams bus for MVP production.
pub struct RedisEventBus {
    client: redis::Client,
    stream_prefix: String,
    memory_fallback: MemoryEventBus,
}

impl RedisEventBus {
    pub fn new(redis_url: &str) -> Result<Self, EventBusError> {
        let client =
            redis::Client::open(redis_url).map_err(|e| EventBusError::Publish(e.to_string()))?;
        Ok(Self {
            client,
            stream_prefix: "arena:events".into(),
            memory_fallback: MemoryEventBus::default(),
        })
    }

    pub fn stream_key(&self, run_id: RunId) -> String {
        format!("{}:{}", self.stream_prefix, run_id.0)
    }
}

#[async_trait]
impl EventBus for RedisEventBus {
    async fn publish(&self, event: ArenaEvent) -> Result<(), EventBusError> {
        // Always keep memory copy so reads work even if redis is down.
        self.memory_fallback.publish(event.clone()).await?;
        let mut conn = self
            .client
            .get_multiplexed_async_connection()
            .await
            .map_err(|e| EventBusError::Publish(e.to_string()))?;
        let payload =
            serde_json::to_string(&event).map_err(|e| EventBusError::Publish(e.to_string()))?;
        let key = self.stream_key(event.run_id);
        let _: String = redis::cmd("XADD")
            .arg(&key)
            .arg("*")
            .arg("payload")
            .arg(payload)
            .query_async(&mut conn)
            .await
            .map_err(|e| EventBusError::Publish(e.to_string()))?;
        Ok(())
    }

    async fn list(&self, run_id: RunId) -> Result<Vec<ArenaEvent>, EventBusError> {
        self.memory_fallback.list(run_id).await
    }
}

pub fn from_redis_url(url: Option<&str>) -> Arc<dyn EventBus> {
    match url {
        Some(u) if !u.is_empty() => match RedisEventBus::new(u) {
            Ok(b) => Arc::new(b),
            Err(_) => Arc::new(MemoryEventBus::default()),
        },
        _ => Arc::new(MemoryEventBus::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_core::RunId;

    #[tokio::test]
    async fn memory_bus_roundtrip() {
        let bus = MemoryEventBus::default();
        let run = RunId::new();
        bus.publish(ArenaEvent::new(run, "run.started", "system", "started"))
            .await
            .unwrap();
        bus.publish(ArenaEvent::new(run, "run.completed", "system", "done"))
            .await
            .unwrap();
        let events = bus.list(run).await.unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].event_type, "run.started");
    }

    #[test]
    fn event_serializes() {
        let e = ArenaEvent::new(RunId::new(), "tool.completed", "agent", "ok");
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["type"], "tool.completed");
    }
}
