pub mod config;
pub mod context;
pub mod event;
pub mod filter;
pub mod protocol;

#[cfg(not(target_arch = "wasm32"))]
pub mod bus;
#[cfg(not(target_arch = "wasm32"))]
pub mod file_sink;
#[cfg(not(target_arch = "wasm32"))]
pub mod processor;

pub use config::TelemetryConfig;
pub use context::SpanContext;
pub use event::{EventKind, TelemetryEvent};
pub use filter::Filter;
pub use protocol::{encode_status, encode_telemetry, parse_frame, Frame};

pub const STATE_NORMAL: u8 = 0;
pub const STATE_ABORT: u8 = 1;
pub const STATE_PAUSED: u8 = 2;

pub trait TelemetryEmitter: Send + Sync {
    fn emit(&self, event: TelemetryEvent);
    fn capture_payload(&self) -> bool {
        false
    }
    fn flush(&self) {}
}

pub struct NoopEmitter;

impl TelemetryEmitter for NoopEmitter {
    fn emit(&self, _event: TelemetryEvent) {}
}
