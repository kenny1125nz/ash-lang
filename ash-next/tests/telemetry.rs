use ash_next::telemetry::{encode_status, parse_frame, Frame};
use ash_next::{run_file_with_options, EventKind, RunOptions, SpanContext, TelemetryEvent};
use serde_json::Value;
use std::path::PathBuf;

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "ash_next_telemetry_{}_{}_{}.jsonl",
        name,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
fn file_telemetry_writes_legacy_envelope_and_payload_gating() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/run/10_code_text_stdout.ash");
    let path = temp_path("file");
    let report = run_file_with_options(
        &fixture,
        RunOptions {
            telemetry_file: Some(path.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(report.failure.is_none());
    let raw = std::fs::read_to_string(&path).unwrap();
    let events: Vec<Value> = raw
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let kinds: Vec<&str> = events
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.first(), Some(&"session_start"));
    assert_eq!(kinds.last(), Some(&"session_end"));
    assert!(kinds.iter().filter(|kind| **kind == "command_exec").count() >= 2);
    for event in &events {
        assert!(event["trace_id"].is_u64());
        assert!(event["span_id"].is_u64());
        assert!(event["origin"].is_string());
        assert!(event["timestamp"].is_u64());
        assert!(event["payload"].is_object());
    }
    let end_command = events
        .iter()
        .rev()
        .find(|event| {
            event["kind"] == "command_exec" && event["payload"].get("duration_ms").is_some()
        })
        .unwrap();
    assert_eq!(end_command["payload"]["cmd"], "printf hello");
    assert!(end_command["payload"]["stdout_len"].is_u64());
    assert!(end_command["payload"].get("stdout").is_none());

    let payload_path = temp_path("payload");
    let _ = run_file_with_options(
        &fixture,
        RunOptions {
            telemetry_file: Some(payload_path.clone()),
            telemetry_payload: true,
            ..Default::default()
        },
    )
    .unwrap();
    let raw = std::fs::read_to_string(&payload_path).unwrap();
    let events: Vec<Value> = raw
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let end_command = events
        .iter()
        .rev()
        .find(|event| {
            event["kind"] == "command_exec" && event["payload"].get("duration_ms").is_some()
        })
        .unwrap();
    assert_eq!(end_command["payload"]["stdout"], "hello");

    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(payload_path);
}

#[test]
fn telemetry_filter_applies_before_file_sink() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/run/10_code_text_stdout.ash");
    let path = temp_path("filter");
    let _ = run_file_with_options(
        &fixture,
        RunOptions {
            telemetry_file: Some(path.clone()),
            telemetry_filter: Some("topic=session_end".to_string()),
            ..Default::default()
        },
    )
    .unwrap();
    let raw = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = raw.lines().collect();
    assert_eq!(lines.len(), 1);
    let event: Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(event["kind"], "session_end");
    let _ = std::fs::remove_file(path);
}

#[test]
fn line_protocol_round_trips_legacy_frames() {
    let status = encode_status("inst-1", "running", "/tmp/flow.ash");
    assert_eq!(status, "STA:inst-1:running:/tmp/flow.ash");
    assert_eq!(
        parse_frame(&status),
        Frame::Status {
            instance_id: "inst-1".to_string(),
            status: "running".to_string(),
            workflow_path: "/tmp/flow.ash".to_string(),
        }
    );

    let event = TelemetryEvent::new(
        SpanContext::root(),
        EventKind::SessionStart,
        serde_json::json!({"flow": "main"}),
    );
    let tel = ash_next::telemetry::encode_telemetry(&event);
    assert!(tel.starts_with("TEL:"));
    match parse_frame(&tel) {
        Frame::Telemetry(value) => {
            assert_eq!(value["kind"], "session_start");
            assert_eq!(value["payload"]["flow"], "main");
        }
        other => panic!("unexpected frame: {other:?}"),
    }
    assert_eq!(
        parse_frame("ABT:stop now"),
        Frame::Control {
            verb: "ABT".to_string(),
            body: "stop now".to_string(),
        }
    );
    assert_eq!(
        parse_frame("unknown:payload"),
        Frame::Other {
            verb: "UNKNOWN".to_string(),
            body: "payload".to_string(),
        }
    );
}

#[test]
fn master_spec_formats() {
    use ash_next::telemetry::bus::parse_master_spec;
    assert_eq!(parse_master_spec("9877"), "ws://localhost:9877");
    assert_eq!(parse_master_spec(":9877"), "ws://localhost:9877");
    assert_eq!(parse_master_spec("example:1234"), "ws://example:1234");
    assert_eq!(parse_master_spec("ws://host:99"), "ws://host:99");
}
