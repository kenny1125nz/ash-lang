use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use super::bus::{resolve_master_url, BusClient};
use super::config::TelemetryConfig;
use super::event::TelemetryEvent;
use super::file_sink::FileSink;
use super::filter::Filter;
use super::protocol::encode_telemetry;
use super::{TelemetryEmitter, STATE_NORMAL};

pub struct Processor {
    filter: Filter,
    capture_payload: bool,
    file: Option<Mutex<FileSink>>,
    bus_tx: Option<SyncSender<String>>,
}

impl Processor {
    pub fn create(config: TelemetryConfig) -> Result<TelemetryRuntime, String> {
        let filter = Filter::new(config.filter.as_deref());
        let capture_payload = filter.capture_payload || config.capture_payload;
        let file = match &config.file_path {
            Some(path) => Some(Mutex::new(FileSink::new(
                path,
                config.max_size_mb,
                config.max_files,
            )?)),
            None => None,
        };

        let mut bus = None;
        let mut bus_tx = None;
        let mut control_state_out = None;
        if let Some(spec) = &config.master_url {
            let url = resolve_master_url(Some(spec), None);
            let (tx, rx) = mpsc::sync_channel::<String>(256);
            let control_state = Arc::new(AtomicU8::new(STATE_NORMAL));
            control_state_out = Some(control_state.clone());
            let shutdown = Arc::new(AtomicBool::new(false));
            let instance_id = config
                .instance_id
                .clone()
                .or_else(|| std::env::var("ASH_EVENT_ID").ok())
                .unwrap_or_else(generate_instance_id);
            let workflow_path = config.workflow_path.clone();
            let client = BusClient {
                instance_id,
                workflow_path,
                control_state,
                shutdown: shutdown.clone(),
            };
            let handle = std::thread::spawn(move || client.connect_loop(&url, rx));
            bus = Some(BusGuard {
                shutdown,
                handle: Some(handle),
            });
            bus_tx = Some(tx);
        }

        let processor = Arc::new(Processor {
            filter,
            capture_payload,
            file,
            bus_tx,
        });
        Ok(TelemetryRuntime {
            emitter: processor,
            control_state: control_state_out,
            bus,
        })
    }
}

impl TelemetryEmitter for Processor {
    fn emit(&self, event: TelemetryEvent) {
        if !self.filter.accept(&event) {
            return;
        }
        if let Some(file) = &self.file {
            if let Ok(json) = serde_json::to_string(&event.to_wire_json()) {
                file.lock().unwrap().write_line(&json);
            }
        }
        if let Some(tx) = &self.bus_tx {
            let frame = encode_telemetry(&event);
            let _ = tx.try_send(frame);
        }
    }

    fn capture_payload(&self) -> bool {
        self.capture_payload
    }

    fn flush(&self) {
        if let Some(file) = &self.file {
            file.lock().unwrap().flush();
        }
    }
}

pub struct TelemetryRuntime {
    pub emitter: Arc<Processor>,
    pub control_state: Option<Arc<AtomicU8>>,
    bus: Option<BusGuard>,
}

impl TelemetryRuntime {
    pub fn shutdown(&mut self) {
        self.emitter.flush();
        if let Some(bus) = &mut self.bus {
            bus.shutdown.store(true, Ordering::Relaxed);
            if let Some(handle) = bus.handle.take() {
                let _ = handle.join();
            }
        }
        self.control_state = None;
    }
}

impl Drop for TelemetryRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct BusGuard {
    shutdown: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

fn generate_instance_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("ash-next-{}-{nanos}", std::process::id())
}
