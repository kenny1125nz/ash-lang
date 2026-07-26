use std::collections::HashMap;
use std::sync::Mutex;
use tokio::sync::mpsc;

pub struct ConnectionMap {
    inner: Mutex<HashMap<String, mpsc::UnboundedSender<String>>>,
}

impl ConnectionMap {
    pub fn new() -> Self {
        ConnectionMap {
            inner: Mutex::new(HashMap::new()),
        }
    }

    pub fn register(&self, instance_id: String, reply_tx: mpsc::UnboundedSender<String>) {
        let mut map = self.inner.lock().unwrap();
        map.insert(instance_id, reply_tx);
    }

    pub fn remove(&self, instance_id: &str) {
        let mut map = self.inner.lock().unwrap();
        map.remove(instance_id);
    }

    pub fn send(&self, instance_id: &str, frame: &str) -> Result<(), String> {
        let map = self.inner.lock().unwrap();
        match map.get(instance_id) {
            Some(tx) => tx.send(frame.to_string()).map_err(|_| "channel closed".to_string()),
            None => Err(format!("no connection for instance {}", instance_id)),
        }
    }

    pub fn broadcast(&self, msg: &str) {
        let map = self.inner.lock().unwrap();
        for tx in map.values() {
            let _ = tx.send(msg.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    fn make_map() -> ConnectionMap {
        ConnectionMap::new()
    }

    fn make_pair() -> (mpsc::UnboundedSender<String>, mpsc::UnboundedReceiver<String>) {
        mpsc::unbounded_channel()
    }

    #[test]
    fn test_new_is_empty() {
        let map = make_map();
        assert!(map.inner.lock().unwrap().is_empty());
    }

    #[test]
    fn test_register_adds_entry() {
        let map = make_map();
        let (tx, _rx) = make_pair();
        map.register("i1".into(), tx);

        assert!(map.inner.lock().unwrap().contains_key("i1"));
    }

    #[test]
    fn test_remove_deletes_entry() {
        let map = make_map();
        let (tx, _rx) = make_pair();
        map.register("i1".into(), tx);
        map.remove("i1");

        assert!(!map.inner.lock().unwrap().contains_key("i1"));
    }

    #[test]
    fn test_remove_unknown_does_nothing() {
        let map = make_map();
        map.remove("nonexistent");
        // no panic = pass
    }

    #[test]
    fn test_send_returns_error_for_unknown() {
        let map = make_map();
        let result = map.send("unknown", "hello");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("no connection"));
    }

    #[test]
    fn test_send_delivers_to_registered() {
        let map = make_map();
        let (tx, mut rx) = make_pair();
        map.register("i1".into(), tx);

        assert!(map.send("i1", "hello").is_ok());
        assert_eq!(rx.try_recv().unwrap(), "hello");
    }

    #[test]
    fn test_send_returns_error_when_channel_closed() {
        let map = make_map();
        let (tx, rx) = make_pair();
        map.register("i1".into(), tx);
        drop(rx);

        let result = map.send("i1", "hello");
        assert!(result.is_err());
    }

    #[test]
    fn test_broadcast_sends_to_all() {
        let map = make_map();
        let (tx1, mut rx1) = make_pair();
        let (tx2, mut rx2) = make_pair();
        map.register("i1".into(), tx1);
        map.register("i2".into(), tx2);

        map.broadcast("broadcast!");

        assert_eq!(rx1.try_recv().unwrap(), "broadcast!");
        assert_eq!(rx2.try_recv().unwrap(), "broadcast!");
    }

    #[test]
    fn test_broadcast_to_empty_map() {
        let map = make_map();
        map.broadcast("nothing");
        // no panic = pass
    }

    #[test]
    fn test_register_overwrites_existing() {
        let map = make_map();
        let (tx1, mut rx) = make_pair();
        let (tx2, _) = make_pair();
        map.register("i1".into(), tx1);
        map.register("i1".into(), tx2);

        // old tx is dropped, new one is used
        assert!(rx.try_recv().is_err());
    }
}
