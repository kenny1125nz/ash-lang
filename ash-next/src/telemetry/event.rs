use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::context::SpanContext;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    SessionStart,
    SessionEnd,
    AgentCall,
    AgentResponse,
    CommandExec,
    Error,
}

impl EventKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            EventKind::SessionStart => "session_start",
            EventKind::SessionEnd => "session_end",
            EventKind::AgentCall => "agent_call",
            EventKind::AgentResponse => "agent_response",
            EventKind::CommandExec => "command_exec",
            EventKind::Error => "error",
        }
    }

    pub fn severity(&self) -> u8 {
        match self {
            EventKind::Error => 3,
            _ => 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TelemetryEvent {
    pub ctx: SpanContext,
    pub timestamp: u128,
    pub kind: EventKind,
    pub payload: Value,
}

impl TelemetryEvent {
    pub fn new(ctx: SpanContext, kind: EventKind, payload: Value) -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        Self {
            ctx,
            timestamp,
            kind,
            payload,
        }
    }

    pub fn to_wire_json(&self) -> Value {
        serde_json::json!({
            "trace_id": self.ctx.trace_id,
            "span_id": self.ctx.span_id,
            "parent_span_id": self.ctx.parent_span_id,
            "origin": self.ctx.origin,
            "timestamp": self.timestamp,
            "kind": self.kind.as_str(),
            "payload": self.payload,
        })
    }
}
