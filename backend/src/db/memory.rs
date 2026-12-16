use super::{matches_filters, DbBackend, Document, Filter};
use async_trait::async_trait;
use dashmap::DashMap;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Default)]
pub struct MemoryDb {
    collections: DashMap<String, RwLock<BTreeMap<String, Map<String, Value>>>>,
}

impl MemoryDb {
    pub fn new() -> Self {
        Self::default()
    }

    fn new_doc_id() -> String {
        Uuid::new_v4().simple().to_string()[..20].to_string()
    }

    fn ensure_col(&self, col: &str) {
        if !self.collections.contains_key(col) {
            self.collections
                .insert(col.to_string(), RwLock::new(BTreeMap::new()));
        }
    }
}

#[async_trait]
impl DbBackend for MemoryDb {
    fn is_memory(&self) -> bool {
        true
    }

    async fn get_doc(&self, col: &str, id: &str) -> Result<Option<Document>, String> {
        let Some(lock) = self.collections.get(col) else {
            return Ok(None);
        };
        let guard = lock.read().await;
        Ok(guard.get(id).cloned().map(|data| Document {
            id: id.to_string(),
            data,
        }))
    }

    async fn set_doc(&self, col: &str, id: &str, data: Map<String, Value>) -> Result<(), String> {
        self.ensure_col(col);
        if let Some(lock) = self.collections.get(col) {
            let mut guard = lock.write().await;
            guard.insert(id.to_string(), data);
        }
        Ok(())
    }

    async fn update_doc(
        &self,
        col: &str,
        id: &str,
        updates: Map<String, Value>,
    ) -> Result<Option<Document>, String> {
        self.ensure_col(col);
        if let Some(lock) = self.collections.get(col) {
            let mut guard = lock.write().await;
            let entry = guard.entry(id.to_string()).or_insert_with(Map::new);
            for (k, v) in updates {
                entry.insert(k, v);
            }
            return Ok(Some(Document {
                id: id.to_string(),
                data: entry.clone(),
            }));
        }
        Ok(None)
    }

    async fn add_doc(&self, col: &str, mut data: Map<String, Value>) -> Result<String, String> {
        self.ensure_col(col);
        let id = Self::new_doc_id();
        data.entry("id".to_string())
            .or_insert_with(|| Value::String(id.clone()));
        if let Some(lock) = self.collections.get(col) {
            let mut guard = lock.write().await;
            guard.insert(id.clone(), data);
        }
        Ok(id)
    }

    async fn delete_doc(&self, col: &str, id: &str) -> Result<bool, String> {
        let Some(lock) = self.collections.get(col) else {
            return Ok(false);
        };
        let mut guard = lock.write().await;
        Ok(guard.remove(id).is_some())
    }

    async fn stream(&self, col: &str) -> Result<Vec<Document>, String> {
        let Some(lock) = self.collections.get(col) else {
            return Ok(Vec::new());
        };
        let guard = lock.read().await;
        Ok(guard
            .iter()
            .map(|(id, data)| Document {
                id: id.clone(),
                data: data.clone(),
            })
            .collect())
    }

    async fn query(
        &self,
        col: &str,
        filters: Vec<Filter>,
        limit: Option<usize>,
    ) -> Result<Vec<Document>, String> {
        let docs = self.stream(col).await?;
        let mut out = Vec::new();
        for doc in docs {
            if matches_filters(&doc, &filters) {
                out.push(doc);
                if let Some(lim) = limit {
                    if out.len() >= lim {
                        break;
                    }
                }
            }
        }
        Ok(out)
    }
}
