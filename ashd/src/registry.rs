use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;
use tokio::sync::mpsc;

#[derive(Clone)]
pub struct ProcessState {
    pub status: String,
    pub workflow_path: String,
    pub last_seen: Instant,
    pub reply_tx: Option<mpsc::UnboundedSender<String>>,
}

pub struct ProcessRegistry {
    inner: Mutex<HashMap<String, ProcessState>>,
    source_names: Mutex<HashMap<String, String>>,
}

impl ProcessRegistry {
    pub fn new() -> Self {
        ProcessRegistry {
            inner: Mutex::new(HashMap::new()),
            source_names: Mutex::new(HashMap::new()),
        }
    }

    pub fn update(
        &self,
        instance_id: String,
        status: String,
        workflow_path: String,
        reply_tx: mpsc::UnboundedSender<String>,
    ) {
        let mut map = self.inner.lock().unwrap();
        map.insert(
            instance_id,
            ProcessState {
                status,
                workflow_path,
                last_seen: Instant::now(),
                reply_tx: Some(reply_tx),
            },
        );
    }

    pub fn disconnect(&self, instance_id: &str) {
        let mut map = self.inner.lock().unwrap();
        if let Some(state) = map.get_mut(instance_id) {
            state.reply_tx = None;
        }
    }

    pub fn get(&self, instance_id: &str) -> Option<ProcessState> {
        let map = self.inner.lock().unwrap();
        map.get(instance_id).cloned()
    }

    pub fn is_source_busy(&self, source_name: &str) -> bool {
        let sources = self.source_names.lock().unwrap();
        let inner = self.inner.lock().unwrap();
        for (instance_id, state) in inner.iter() {
            if let Some(src) = sources.get(instance_id) {
                if src == source_name && (state.status == "running" || state.status == "paused") {
                    return true;
                }
            }
        }
        false
    }

    pub fn source_from_instance(&self, instance_id: &str) -> Option<String> {
        let sources = self.source_names.lock().unwrap();
        sources.get(instance_id).cloned()
    }

    pub fn set_source(&self, instance_id: String, source_name: String) {
        let mut sources = self.source_names.lock().unwrap();
        sources.insert(instance_id, source_name);
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    fn make_registry() -> ProcessRegistry {
        ProcessRegistry::new()
    }

    fn make_tx() -> mpsc::UnboundedSender<String> {
        let (tx, _rx) = mpsc::unbounded_channel();
        tx
    }

    #[test]
    fn test_new_is_empty() {
        let reg = make_registry();
        assert!(reg.inner.lock().unwrap().is_empty());
        assert!(reg.source_names.lock().unwrap().is_empty());
    }

    #[test]
    fn test_update_adds_process() {
        let reg = make_registry();
        reg.update("i1".into(), "running".into(), "/path".into(), make_tx());

        let state = reg.get("i1");
        assert!(state.is_some());
        let s = state.unwrap();
        assert_eq!(s.status, "running");
        assert_eq!(s.workflow_path, "/path");
        assert!(s.reply_tx.is_some());
    }

    #[test]
    fn test_get_returns_none_for_unknown() {
        let reg = make_registry();
        assert!(reg.get("unknown").is_none());
    }

    #[test]
    fn test_update_overwrites_existing() {
        let reg = make_registry();
        reg.update("i1".into(), "running".into(), "/a".into(), make_tx());
        reg.update("i1".into(), "completed".into(), "/b".into(), make_tx());

        let state = reg.get("i1").unwrap();
        assert_eq!(state.status, "completed");
        assert_eq!(state.workflow_path, "/b");
    }

    #[test]
    fn test_disconnect_clears_reply_tx() {
        let reg = make_registry();
        reg.update("i1".into(), "running".into(), "/p".into(), make_tx());
        assert!(reg.get("i1").unwrap().reply_tx.is_some());

        reg.disconnect("i1");
        assert!(reg.get("i1").unwrap().reply_tx.is_none());
    }

    #[test]
    fn test_disconnect_unknown_does_nothing() {
        let reg = make_registry();
        reg.disconnect("nonexistent");
        // no panic = pass
    }

    #[test]
    fn test_set_source_and_source_from_instance() {
        let reg = make_registry();
        reg.update("i1".into(), "running".into(), "/p".into(), make_tx());
        reg.set_source("i1".into(), "src_a".into());

        assert_eq!(reg.source_from_instance("i1"), Some("src_a".into()));
        assert_eq!(reg.source_from_instance("unknown"), None);
    }

    #[test]
    fn test_is_source_busy_returns_true_for_running() {
        let reg = make_registry();
        reg.update("i1".into(), "running".into(), "/p".into(), make_tx());
        reg.set_source("i1".into(), "src_a".into());

        assert!(reg.is_source_busy("src_a"));
    }

    #[test]
    fn test_is_source_busy_returns_true_for_paused() {
        let reg = make_registry();
        reg.update("i1".into(), "paused".into(), "/p".into(), make_tx());
        reg.set_source("i1".into(), "src_a".into());

        assert!(reg.is_source_busy("src_a"));
    }

    #[test]
    fn test_is_source_busy_returns_false_for_completed() {
        let reg = make_registry();
        reg.update("i1".into(), "completed".into(), "/p".into(), make_tx());
        reg.set_source("i1".into(), "src_a".into());

        assert!(!reg.is_source_busy("src_a"));
    }

    #[test]
    fn test_is_source_busy_returns_false_for_failed() {
        let reg = make_registry();
        reg.update("i1".into(), "failed".into(), "/p".into(), make_tx());
        reg.set_source("i1".into(), "src_a".into());

        assert!(!reg.is_source_busy("src_a"));
    }

    #[test]
    fn test_is_source_busy_returns_false_for_unknown_source() {
        let reg = make_registry();
        reg.update("i1".into(), "running".into(), "/p".into(), make_tx());
        reg.set_source("i1".into(), "src_a".into());

        assert!(!reg.is_source_busy("src_b"));
    }

    #[test]
    fn test_is_source_busy_multiple_instances() {
        let reg = make_registry();
        reg.update("i1".into(), "running".into(), "/p".into(), make_tx());
        reg.update("i2".into(), "completed".into(), "/p".into(), make_tx());
        reg.set_source("i1".into(), "src_a".into());
        reg.set_source("i2".into(), "src_a".into());

        // Busy because i1 is still running
        assert!(reg.is_source_busy("src_a"));
    }

    #[test]
    fn test_is_source_busy_all_completed() {
        let reg = make_registry();
        reg.update("i1".into(), "completed".into(), "/p".into(), make_tx());
        reg.update("i2".into(), "completed".into(), "/p".into(), make_tx());
        reg.set_source("i1".into(), "src_a".into());
        reg.set_source("i2".into(), "src_a".into());

        assert!(!reg.is_source_busy("src_a"));
    }
}
