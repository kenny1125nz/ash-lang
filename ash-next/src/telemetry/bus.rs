use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use super::protocol::encode_status;
use super::{STATE_ABORT, STATE_NORMAL, STATE_PAUSED};

const RECONNECT_BASE: Duration = Duration::from_secs(1);
const RECONNECT_MAX: Duration = Duration::from_secs(30);
const POLL_INTERVAL: Duration = Duration::from_millis(10);

pub struct BusClient {
    pub instance_id: String,
    pub workflow_path: String,
    pub control_state: Arc<AtomicU8>,
    pub shutdown: Arc<AtomicBool>,
}

impl BusClient {
    pub fn connect_loop(&self, url: &str, rx: Receiver<String>) {
        let mut backoff = RECONNECT_BASE;
        loop {
            if self.shutdown.load(Ordering::Relaxed) {
                return;
            }
            match self.connect_and_run(url, &rx) {
                Ok(()) => return,
                Err(err) => {
                    if self.shutdown.load(Ordering::Relaxed) {
                        return;
                    }
                    if std::env::var("ASH_TELEMETRY_DEBUG").is_ok() {
                        eprintln!("telemetry bus: {err} — reconnecting in {}s", backoff.as_secs());
                    }
                    let mut remaining = backoff;
                    while remaining > std::time::Duration::ZERO
                        && !self.shutdown.load(Ordering::Relaxed)
                    {
                        let slice = remaining.min(Duration::from_millis(100));
                        thread::sleep(slice);
                        remaining = remaining.saturating_sub(slice);
                    }
                    backoff = (backoff * 2).min(RECONNECT_MAX);
                }
            }
        }
    }

    fn connect_and_run(&self, url: &str, rx: &Receiver<String>) -> Result<(), String> {
        let (mut ws, _) = tungstenite::connect(url).map_err(|err| format!("connect: {err}"))?;
        if let tungstenite::stream::MaybeTlsStream::Plain(tcp) = ws.get_ref() {
            let _ = tcp.set_nonblocking(true);
        }
        self.send_status(&mut ws, "running")?;

        loop {
            if self.shutdown.load(Ordering::Relaxed) {
                let _ = self.send_status(&mut ws, "completed");
                let _ = ws.close(None);
                return Ok(());
            }

            match ws.read() {
                Ok(tungstenite::Message::Text(text)) => {
                    if text.starts_with("ABT:") {
                        self.control_state.store(STATE_ABORT, Ordering::Relaxed);
                        let _ = self.send_status(&mut ws, "cancelled");
                        let _ = ws.close(None);
                        return Ok(());
                    } else if text.starts_with("PAU:") {
                        self.control_state.store(STATE_PAUSED, Ordering::Relaxed);
                    } else if text.starts_with("RES:") {
                        self.control_state.store(STATE_NORMAL, Ordering::Relaxed);
                        let _ = self.send_status(&mut ws, "running");
                    }
                }
                Ok(tungstenite::Message::Ping(data)) => {
                    let _ = ws.send(tungstenite::Message::Pong(data));
                }
                Ok(tungstenite::Message::Close(_)) => {
                    return Err("connection closed by peer".to_string());
                }
                Err(tungstenite::Error::Io(ref err))
                    if err.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(err) => return Err(format!("read: {err}")),
                _ => {}
            }

            match rx.try_recv() {
                Ok(frame) => {
                    if let Err(err) = ws.send(tungstenite::Message::Text(frame)) {
                        return Err(format!("write: {err}"));
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    let _ = self.send_status(&mut ws, "completed");
                    let _ = ws.close(None);
                    return Ok(());
                }
            }
            thread::sleep(POLL_INTERVAL);
        }
    }

    fn send_status(
        &self,
        ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>,
        status: &str,
    ) -> Result<(), String> {
        let frame = encode_status(&self.instance_id, status, &self.workflow_path);
        ws.send(tungstenite::Message::Text(frame))
            .map_err(|err| format!("status write: {err}"))
    }
}

pub fn resolve_master_url(cli_master: Option<&str>, config_url: Option<&str>) -> String {
    if let Some(spec) = cli_master {
        return parse_master_spec(spec);
    }
    if let Ok(url) = std::env::var("ASHD_WS_URL") {
        if !url.trim().is_empty() {
            return url;
        }
    }
    if let Some(url) = config_url {
        if !url.trim().is_empty() {
            return url.to_string();
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let sock_path = PathBuf::from(home).join(".ash/ashd.sock");
    if let Ok(contents) = std::fs::read_to_string(sock_path) {
        let url = contents.trim().to_string();
        if !url.is_empty() {
            return url;
        }
    }
    "ws://127.0.0.1:9877".to_string()
}

pub fn parse_master_spec(spec: &str) -> String {
    let spec = spec.trim();
    if spec.starts_with("ws://") || spec.starts_with("wss://") {
        return spec.to_string();
    }
    if let Some(rest) = spec.strip_prefix(':') {
        return format!("ws://localhost:{rest}");
    }
    if spec.chars().all(|ch| ch.is_ascii_digit()) && !spec.is_empty() {
        return format!("ws://localhost:{spec}");
    }
    if let Some((host, port)) = spec.rsplit_once(':') {
        return format!("ws://{host}:{port}");
    }
    format!("ws://{spec}:9877")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::mpsc;
    
    #[test]
    fn bus_client_sends_telemetry_and_applies_controls() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            let first = ws.read().unwrap();
            let first_text = match first {
                tungstenite::Message::Text(text) => text.to_string(),
                other => panic!("expected STA, got {other:?}"),
            };
            assert!(first_text.contains("STA:inst-test:running:"));

            ws.send(tungstenite::Message::Text("PAU:".to_string()))
                .unwrap();
            let second = ws.read().unwrap();
            let second_text = match second {
                tungstenite::Message::Text(text) => text.to_string(),
                other => panic!("expected TEL, got {other:?}"),
            };
            assert!(second_text.starts_with("TEL:"));

            ws.send(tungstenite::Message::Text("RES:".to_string()))
                .unwrap();
            ws.send(tungstenite::Message::Text("ABT:test".to_string()))
                .unwrap();
            let mut saw_cancelled = false;
            for _ in 0..10 {
                match ws.read() {
                    Ok(tungstenite::Message::Text(text)) => {
                        if text.contains("STA:inst-test:cancelled:") {
                            saw_cancelled = true;
                            break;
                        }
                    }
                    Ok(tungstenite::Message::Close(_)) | Err(_) => break,
                    _ => {}
                }
            }
            assert!(saw_cancelled, "server did not see cancelled status");
        });

        let (tx, rx) = mpsc::sync_channel(4);
        tx.send("TEL:{\"kind\":\"session_start\",\"payload\":{}}".to_string())
            .unwrap();
        let control = Arc::new(AtomicU8::new(STATE_NORMAL));
        let shutdown = Arc::new(AtomicBool::new(false));
        let client = BusClient {
            instance_id: "inst-test".to_string(),
            workflow_path: "/tmp/test.ash".to_string(),
            control_state: control.clone(),
            shutdown: shutdown.clone(),
        };
        let url = format!("ws://{}", addr);
        let handle = std::thread::spawn(move || client.connect_loop(&url, rx));
        handle.join().unwrap();
        server.join().unwrap();
        assert_eq!(control.load(Ordering::Relaxed), STATE_ABORT);
    }
}
