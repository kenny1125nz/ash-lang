use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

const STATE_FILE: &str = "execution_state.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActorResult {
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LastRun {
    pub task_id: String,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionState {
    pub task_id: String,
    pub file_path: String,
    pub status: String,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub exit_code: Option<i32>,
    pub stdout: Option<String>,
    pub stderr: Option<String>,
    pub actor_results: Vec<ActorResult>,
}

impl ExecutionState {
    pub fn new(task_id: String, file_path: String) -> Self {
        ExecutionState {
            task_id,
            file_path,
            status: "pending".into(),
            started_at: None,
            finished_at: None,
            exit_code: None,
            stdout: None,
            stderr: None,
            actor_results: vec![],
        }
    }

    pub fn last_run(&self) -> Option<LastRun> {
        if self.started_at.is_some() {
            Some(LastRun {
                task_id: self.task_id.clone(),
                started_at: self.started_at,
                finished_at: self.finished_at,
                exit_code: self.exit_code,
            })
        } else {
            None
        }
    }
}

pub struct ExecutionStore {
    inner: Mutex<HashMap<String, ExecutionState>>,
}

impl ExecutionStore {
    pub fn new() -> Self {
        ExecutionStore {
            inner: Mutex::new(HashMap::new()),
        }
    }

    pub fn get(&self, task_id: &str) -> Option<ExecutionState> {
        self.inner.lock().unwrap().get(task_id).cloned()
    }

    pub fn set(&self, state: ExecutionState) {
        self.inner.lock().unwrap().insert(state.task_id.clone(), state);
    }

    pub fn status_for_path(&self, rel_path: &str) -> Option<(String, Option<LastRun>)> {
        let inner = self.inner.lock().unwrap();
        let mut best: Option<&ExecutionState> = None;
        for state in inner.values() {
            if state.file_path == rel_path {
                let is_active = state.status == "running" || state.status == "passed" || state.status == "failed" || state.status == "pending";
                if is_active {
                    match best {
                        None => best = Some(state),
                        Some(prev) => {
                            if state.started_at > prev.started_at {
                                best = Some(state);
                            }
                        }
                    }
                }
            }
        }
        best.map(|s| {
            let status = s.status.clone();
            let lr = if s.started_at.is_some() {
                s.last_run()
            } else {
                None
            };
            (status, lr)
        })
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().len()
    }
}

pub fn load_execution_store(project_root: &Path) -> ExecutionStore {
    let path = project_root.join(".ash").join(STATE_FILE);
    let store = ExecutionStore::new();
    if let Ok(content) = std::fs::read_to_string(&path) {
        if let Ok(map) = serde_json::from_str::<HashMap<String, ExecutionState>>(&content) {
            *store.inner.lock().unwrap() = map;
        }
    }
    store
}

pub fn save_execution_store(project_root: &Path, store: &ExecutionStore) {
    let path = project_root.join(".ash").join(STATE_FILE);
    let map = store.inner.lock().unwrap().clone();
    match serde_json::to_string_pretty(&map) {
        Ok(json) => {
            if let Err(e) = std::fs::write(&path, json) {
                log::error!("failed to write execution state to {}: {}", path.display(), e);
            }
        }
        Err(e) => {
            log::error!("failed to serialize execution state: {}", e);
        }
    }
}
