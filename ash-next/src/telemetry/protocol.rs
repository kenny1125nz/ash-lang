use serde_json::Value;

use super::event::TelemetryEvent;

#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    Status {
        instance_id: String,
        status: String,
        workflow_path: String,
    },
    Telemetry(Value),
    Control {
        verb: String,
        body: String,
    },
    Other {
        verb: String,
        body: String,
    },
}

pub fn encode_status(instance_id: &str, status: &str, workflow_path: &str) -> String {
    format!("STA:{instance_id}:{status}:{workflow_path}")
}

pub fn encode_telemetry(event: &TelemetryEvent) -> String {
    let json = serde_json::to_string(&event.to_wire_json()).unwrap_or_default();
    format!("TEL:{json}")
}

pub fn parse_frame(line: &str) -> Frame {
    let (verb, body) = match line.split_once(':') {
        Some((verb, body)) => (verb.to_uppercase(), body.to_string()),
        None => (line.to_uppercase(), String::new()),
    };
    match verb.as_str() {
        "STA" => {
            let mut parts = body.splitn(3, ':');
            let instance_id = parts.next().unwrap_or_default().to_string();
            let status = parts.next().unwrap_or_default().to_string();
            let workflow_path = parts.next().unwrap_or_default().to_string();
            Frame::Status {
                instance_id,
                status,
                workflow_path,
            }
        }
        "TEL" => match serde_json::from_str::<Value>(&body) {
            Ok(value) => Frame::Telemetry(value),
            Err(_) => Frame::Other { verb, body },
        },
        "ABT" | "PAU" | "RES" => Frame::Control { verb, body },
        _ => Frame::Other { verb, body },
    }
}
