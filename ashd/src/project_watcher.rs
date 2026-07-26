use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use notify::{Event, EventKind, RecursiveMode, Watcher, Config, RecommendedWatcher};
use serde_json::json;
use tokio::sync::broadcast;

pub struct ProjectWatcherManager {
    inner: Mutex<HashMap<String, WatcherEntry>>,
}

struct WatcherEntry {
    _watcher: RecommendedWatcher,
    tx: broadcast::Sender<String>,
    client_count: usize,
}

impl ProjectWatcherManager {
    pub fn new() -> Arc<Self> {
        Arc::new(ProjectWatcherManager {
            inner: Mutex::new(HashMap::new()),
        })
    }

    pub fn subscribe(
        self: &Arc<Self>,
        project_root: PathBuf,
        project_id: &str,
    ) -> broadcast::Receiver<String> {
        let mut inner = self.inner.lock().unwrap();

        if let Some(entry) = inner.get_mut(project_id) {
            entry.client_count += 1;
            return entry.tx.subscribe();
        }

        let (tx, rx) = broadcast::channel(256);
        let pid = project_id.to_string();
        let sender = tx.clone();
        let renames: Arc<Mutex<Vec<PathBuf>>> = Arc::new(Mutex::new(Vec::new()));
        let renames_clone = renames.clone();
        let root_for_watcher = project_root.clone();

        let watcher_result = RecommendedWatcher::new(
            move |event: Result<Event, notify::Error>| {
                if let Ok(event) = event {
                    handle_event(&event, &root_for_watcher, &sender, &renames_clone);
                }
            },
            Config::default(),
        );

        match watcher_result {
            Ok(mut w) => {
                if let Err(e) = w.watch(&project_root, RecursiveMode::Recursive) {
                    log::error!("failed to watch directory {}: {}", project_root.display(), e);
                }
                inner.insert(
                    pid,
                    WatcherEntry {
                        _watcher: w,
                        tx: tx.clone(),
                        client_count: 1,
                    },
                );
            }
            Err(e) => {
                log::error!("failed to create watcher: {}", e);
            }
        }

        rx
    }

    pub fn unsubscribe(self: &Arc<Self>, project_id: &str) {
        let mut inner = self.inner.lock().unwrap();
        if let Some(entry) = inner.get_mut(project_id) {
            entry.client_count = entry.client_count.saturating_sub(1);
            if entry.client_count == 0 {
                inner.remove(project_id);
            }
        }
    }

    pub fn broadcast_to_subscribers(self: &Arc<Self>, project_id: &str, msg: &str) {
        let inner = self.inner.lock().unwrap();
        if let Some(entry) = inner.get(project_id) {
            let _ = entry.tx.send(msg.to_string());
        }
    }

    pub fn is_watching(self: &Arc<Self>, project_id: &str) -> bool {
        self.inner.lock().unwrap().contains_key(project_id)
    }
}

fn handle_event(
    event: &Event,
    project_root: &Path,
    tx: &broadcast::Sender<String>,
    renames: &Mutex<Vec<PathBuf>>,
) {
    match &event.kind {
        EventKind::Modify(kind) => {
            if let notify::event::ModifyKind::Data(_) = kind {
                for path in &event.paths {
                    if let Some(rel) = make_relative(path, project_root) {
                        if let Some(content) = read_file_content(path) {
                            let msg = serde_json::to_string(&json!({
                                "op": "update",
                                "path": rel,
                                "value": content,
                            }))
                            .unwrap_or_default();
                            let _ = tx.send(msg);
                        }
                    }
                }
            } else if let notify::event::ModifyKind::Name(rename_kind) = kind {
                match rename_kind {
                    notify::event::RenameMode::From => {
                        if let Some(path) = event.paths.first() {
                            renames.lock().unwrap().push(path.clone());
                        }
                    }
                    notify::event::RenameMode::To => {
                        if let Some(path) = event.paths.first() {
                            let old = {
                                let pending = renames.lock().unwrap();
                                pending.iter().position(|p| p.parent() == path.parent()).map(|i| pending[i].clone())
                            };
                            if let Some(old_path) = old {
                                renames.lock().unwrap().retain(|p| *p != old_path);
                                if let (Some(old_rel), Some(new_rel)) = (
                                    make_relative(&old_path, project_root),
                                    make_relative(path, project_root),
                                ) {
                                    let msg = serde_json::to_string(&json!({
                                        "op": "tree",
                                        "action": "rename",
                                        "path": old_rel,
                                        "newPath": new_rel,
                                    }))
                                    .unwrap_or_default();
                                    let _ = tx.send(msg);
                                }
                            } else {
                                send_create(path, project_root, tx);
                            }
                        }
                    }
                    notify::event::RenameMode::Both => {
                        if event.paths.len() >= 2 {
                            if let (Some(old_rel), Some(new_rel)) = (
                                make_relative(&event.paths[0], project_root),
                                make_relative(&event.paths[1], project_root),
                            ) {
                                let msg = serde_json::to_string(&json!({
                                    "op": "tree",
                                    "action": "rename",
                                    "path": old_rel,
                                    "newPath": new_rel,
                                }))
                                .unwrap_or_default();
                                let _ = tx.send(msg);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        EventKind::Create(_) => {
            for path in &event.paths {
                let is_rename = {
                    let pending = renames.lock().unwrap();
                    pending.iter().any(|p| p.parent() == path.parent())
                };
                if is_rename {
                    let old_path = {
                        let mut pending = renames.lock().unwrap();
                        let idx = pending.iter().position(|p| p.parent() == path.parent());
                        idx.map(|i| pending.remove(i))
                    };
                    if let Some(old_path) = old_path {
                        if let (Some(old_rel), Some(new_rel)) = (
                            make_relative(&old_path, project_root),
                            make_relative(path, project_root),
                        ) {
                            let msg = serde_json::to_string(&json!({
                                "op": "tree",
                                "action": "rename",
                                "path": old_rel,
                                "newPath": new_rel,
                            }))
                            .unwrap_or_default();
                            let _ = tx.send(msg);
                        }
                    }
                } else {
                    send_create(path, project_root, tx);
                }
            }
        }
        EventKind::Remove(_) => {
            for path in &event.paths {
                if let Some(rel) = make_relative(path, project_root) {
                    let msg = serde_json::to_string(&json!({
                        "op": "tree",
                        "action": "delete",
                        "path": rel,
                    }))
                    .unwrap_or_default();
                    let _ = tx.send(msg);
                }
            }
        }
        _ => {}
    }
}

fn send_create(path: &Path, project_root: &Path, tx: &broadcast::Sender<String>) {
    if let Some(rel) = make_relative(path, project_root) {
        let is_dir = path.is_dir() || path.metadata().map(|m| m.is_dir()).unwrap_or(false);
        let node = if is_dir {
            json!({ "name": path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(), "children": [] })
        } else {
            json!({ "name": path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default() })
        };
        let msg = serde_json::to_string(&json!({
            "op": "tree",
            "action": "create",
            "path": rel,
            "node": node,
        }))
        .unwrap_or_default();
        let _ = tx.send(msg);
    }
}

fn make_relative(path: &Path, project_root: &Path) -> Option<String> {
    path.strip_prefix(project_root)
        .ok()
        .map(|p| p.to_string_lossy().to_string())
}

fn read_file_content(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}
