//! Persistent daily quota management.
//!
//! The state is a JSON object of the form:
//!
//! ```json
//! { "google": { "date": "2026-12-03", "count": 42 } }
//! ```
//!
//! Counters reset automatically when the local date changes.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Map, Value};

/// Thread-safe manager for per-API daily request quotas.
#[derive(Debug)]
pub struct QuotaManager {
    file_path: PathBuf,
    state: Mutex<Map<String, Value>>,
}

impl QuotaManager {
    /// Creates a manager backed by `state_file_path`.
    ///
    /// A missing or invalid file is treated as empty state.
    pub fn new(state_file_path: impl Into<PathBuf>) -> Self {
        let file_path = state_file_path.into();
        let state = Self::load(&file_path);
        Self {
            file_path,
            state: Mutex::new(state),
        }
    }

    fn load(path: &Path) -> Map<String, Value> {
        match fs::read_to_string(path) {
            Ok(contents) => match serde_json::from_str::<Value>(&contents) {
                Ok(Value::Object(map)) => map,
                _ => Map::new(),
            },
            Err(_) => Map::new(),
        }
    }

    fn save(&self, state: &Map<String, Value>) {
        if let Ok(serialized) = serde_json::to_string_pretty(state) {
            let _ = fs::write(&self.file_path, serialized);
        }
    }

    fn current_date() -> String {
        chrono::Local::now().format("%Y-%m-%d").to_string()
    }

    /// Tries to reserve a request slot for `api_name`.
    ///
    /// * `limit <= 0` means unlimited and always succeeds (without touching
    ///   the state file, matching the C++ implementation).
    /// * Returns `false` when the daily limit has been reached.
    pub fn try_consume(&self, api_name: &str, limit: i64) -> bool {
        if limit <= 0 {
            return true;
        }

        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let today = Self::current_date();

        let needs_reset = match state.get(api_name) {
            Some(Value::Object(entry)) => {
                entry.get("date").and_then(Value::as_str) != Some(today.as_str())
            }
            _ => true,
        };

        if needs_reset {
            let mut entry = Map::new();
            entry.insert("date".to_string(), Value::String(today));
            entry.insert("count".to_string(), Value::from(0));
            state.insert(api_name.to_string(), Value::Object(entry));
        }

        let current_count = state
            .get(api_name)
            .and_then(|entry| entry.get("count"))
            .and_then(Value::as_i64)
            .unwrap_or(0);

        if current_count >= limit {
            return false;
        }

        if let Some(Value::Object(entry)) = state.get_mut(api_name) {
            entry.insert("count".to_string(), Value::from(current_count + 1));
        }

        self.save(&state);
        true
    }

    /// Path of the backing state file.
    pub fn file_path(&self) -> &Path {
        &self.file_path
    }
}
