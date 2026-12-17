pub mod firestore;
pub mod memory;
pub mod seed;

use async_trait::async_trait;
use serde_json::{Map, Value};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Document {
    pub id: String,
    pub data: Map<String, Value>,
}

impl Document {
    pub fn into_value_with_id(mut self) -> Value {
        self.data
            .entry("id".to_string())
            .or_insert_with(|| Value::String(self.id.clone()));
        Value::Object(self.data)
    }

    pub fn to_value_with_id(&self) -> Value {
        let mut map = self.data.clone();
        map.entry("id".to_string())
            .or_insert_with(|| Value::String(self.id.clone()));
        Value::Object(map)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.data.get(key).and_then(|v| v.as_str())
    }

    pub fn get_f64(&self, key: &str) -> Option<f64> {
        self.data.get(key).and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_i64().map(|i| i as f64))
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        })
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.data.get(key).and_then(|v| v.as_bool())
    }
}

#[derive(Clone, Debug)]
pub enum WhereOp {
    Eq(Value),
    In(Vec<Value>),
    Gte(Value),
    Lte(Value),
}

#[derive(Clone, Debug)]
pub struct Filter {
    pub field: String,
    pub op: WhereOp,
}

impl Filter {
    pub fn eq(field: impl Into<String>, val: impl Into<Value>) -> Self {
        Self {
            field: field.into(),
            op: WhereOp::Eq(val.into()),
        }
    }

    pub fn is_in(field: impl Into<String>, vals: Vec<Value>) -> Self {
        Self {
            field: field.into(),
            op: WhereOp::In(vals),
        }
    }

    pub fn gte(field: impl Into<String>, val: impl Into<Value>) -> Self {
        Self {
            field: field.into(),
            op: WhereOp::Gte(val.into()),
        }
    }

    pub fn lte(field: impl Into<String>, val: impl Into<Value>) -> Self {
        Self {
            field: field.into(),
            op: WhereOp::Lte(val.into()),
        }
    }
}

#[async_trait]
pub trait DbBackend: Send + Sync {
    fn is_memory(&self) -> bool;
    async fn get_doc(&self, col: &str, id: &str) -> Result<Option<Document>, String>;
    async fn set_doc(&self, col: &str, id: &str, data: Map<String, Value>) -> Result<(), String>;
    async fn update_doc(
        &self,
        col: &str,
        id: &str,
        updates: Map<String, Value>,
    ) -> Result<Option<Document>, String>;
    async fn add_doc(&self, col: &str, data: Map<String, Value>) -> Result<String, String>;
    async fn delete_doc(&self, col: &str, id: &str) -> Result<bool, String>;
    async fn stream(&self, col: &str) -> Result<Vec<Document>, String>;
    async fn query(
        &self,
        col: &str,
        filters: Vec<Filter>,
        limit: Option<usize>,
    ) -> Result<Vec<Document>, String>;
}

pub type SharedDb = Arc<dyn DbBackend>;

tokio::task_local! {
    pub static DEMO_SANDBOX_ACTIVE: bool;
}

pub fn is_demo_sandbox_active() -> bool {
    DEMO_SANDBOX_ACTIVE.try_with(|v| *v).unwrap_or(false)
}

/// Routes database calls to an isolated in-memory fake-data sandbox whenever
/// the current request belongs to a read-only demo preview session.
pub struct RoutingDb {
    pub primary: SharedDb,
    pub demo_sandbox: SharedDb,
}

impl RoutingDb {
    pub fn new(primary: SharedDb, demo_sandbox: SharedDb) -> Self {
        Self {
            primary,
            demo_sandbox,
        }
    }

    fn active(&self) -> &dyn DbBackend {
        if is_demo_sandbox_active() {
            self.demo_sandbox.as_ref()
        } else {
            self.primary.as_ref()
        }
    }
}

#[async_trait]
impl DbBackend for RoutingDb {
    fn is_memory(&self) -> bool {
        self.active().is_memory()
    }

    async fn get_doc(&self, col: &str, id: &str) -> Result<Option<Document>, String> {
        self.active().get_doc(col, id).await
    }

    async fn set_doc(&self, col: &str, id: &str, data: Map<String, Value>) -> Result<(), String> {
        if is_demo_sandbox_active() {
            return Err("Demo preview accounts are read-only. Changes cannot be saved.".into());
        }
        self.primary.set_doc(col, id, data).await
    }

    async fn update_doc(
        &self,
        col: &str,
        id: &str,
        updates: Map<String, Value>,
    ) -> Result<Option<Document>, String> {
        if is_demo_sandbox_active() {
            return Err("Demo preview accounts are read-only. Changes cannot be saved.".into());
        }
        self.primary.update_doc(col, id, updates).await
    }

    async fn add_doc(&self, col: &str, data: Map<String, Value>) -> Result<String, String> {
        if is_demo_sandbox_active() {
            return Err("Demo preview accounts are read-only. Changes cannot be saved.".into());
        }
        self.primary.add_doc(col, data).await
    }

    async fn delete_doc(&self, col: &str, id: &str) -> Result<bool, String> {
        if is_demo_sandbox_active() {
            return Err("Demo preview accounts are read-only. Changes cannot be saved.".into());
        }
        self.primary.delete_doc(col, id).await
    }

    async fn stream(&self, col: &str) -> Result<Vec<Document>, String> {
        self.active().stream(col).await
    }

    async fn query(
        &self,
        col: &str,
        filters: Vec<Filter>,
        limit: Option<usize>,
    ) -> Result<Vec<Document>, String> {
        self.active().query(col, filters, limit).await
    }
}

pub fn matches_filters(doc: &Document, filters: &[Filter]) -> bool {
    for f in filters {
        let field_val = doc.data.get(&f.field).unwrap_or(&Value::Null);
        let ok = match &f.op {
            WhereOp::Eq(target) => values_equal(field_val, target),
            WhereOp::In(list) => list.iter().any(|item| values_equal(field_val, item)),
            WhereOp::Gte(target) => compare_values(field_val, target)
                .map(|ord| ord != std::cmp::Ordering::Less)
                .unwrap_or(false),
            WhereOp::Lte(target) => compare_values(field_val, target)
                .map(|ord| ord != std::cmp::Ordering::Greater)
                .unwrap_or(false),
        };
        if !ok {
            return false;
        }
    }
    true
}

fn values_equal(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    match (a.as_f64(), b.as_f64()) {
        (Some(fa), Some(fb)) => (fa - fb).abs() < 1e-9,
        _ => false,
    }
}

fn compare_values(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::String(sa), Value::String(sb)) => Some(sa.cmp(sb)),
        _ => match (a.as_f64(), b.as_f64()) {
            (Some(fa), Some(fb)) => fa.partial_cmp(&fb),
            _ => None,
        },
    }
}

pub fn safe_sort_key(val: Option<&Value>) -> String {
    match val {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
    }
}
