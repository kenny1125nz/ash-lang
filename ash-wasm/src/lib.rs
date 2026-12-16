use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

use wasm_bindgen::prelude::*;

fn output_callback() -> &'static Mutex<Option<js_sys::Function>> {
    static CB: OnceLock<Mutex<Option<js_sys::Function>>> = OnceLock::new();
    CB.get_or_init(|| Mutex::new(None))
}

fn agent_callback() -> &'static Mutex<Option<js_sys::Function>> {
    static CB: OnceLock<Mutex<Option<js_sys::Function>>> = OnceLock::new();
    CB.get_or_init(|| Mutex::new(None))
}

fn repl_buffer() -> &'static Mutex<String> {
    static BUF: OnceLock<Mutex<String>> = OnceLock::new();
    BUF.get_or_init(|| Mutex::new(String::new()))
}

fn emit_output(text: &str) {
    if let Some(cb) = output_callback().lock().unwrap().as_ref() {
        let this = JsValue::null();
        let arg = JsValue::from_str(text);
        let _ = cb.call1(&this, &arg);
    }
}

#[wasm_bindgen]
pub fn set_output_callback(cb: js_sys::Function) {
    *output_callback().lock().unwrap() = Some(cb);
}

#[wasm_bindgen]
pub fn register_agent_callback(cb: js_sys::Function) {
    *agent_callback().lock().unwrap() = Some(cb);
}

#[wasm_bindgen]
pub fn parse(source: &str) -> String {
    match ash_next::parse_source(source) {
        Ok(file) => format!("{file:#?}"),
        Err(diag) => format!(
            "Parse error: {} at {}:{}",
            diag.message, diag.line, diag.column
        ),
    }
}

#[wasm_bindgen]
pub fn check(source: &str) -> String {
    match ash_next::check_source(source) {
        Ok(_) => "[]".to_string(),
        Err(diags) => {
            let values: Vec<serde_json::Value> = diags
                .iter()
                .map(|diag| {
                    serde_json::json!({
                        "code": diag.code,
                        "message": diag.message,
                        "line": diag.line,
                        "column": diag.column,
                    })
                })
                .collect();
            serde_json::to_string(&values).unwrap_or_else(|_| "[]".to_string())
        }
    }
}

#[wasm_bindgen]
pub fn run(source: &str) -> String {
    match ash_next::run_source(source, None) {
        Ok(report) => {
            let mut out = String::new();
            for line in &report.stdout {
                let _ = writeln!(out, "{line}");
                emit_output(&format!("{line}\n"));
            }
            if let Some(failure) = report.failure {
                let message = format!(
                    "Error [{}]: {} ({}:{})",
                    failure.kind, failure.reason, failure.unit, failure.step
                );
                let _ = writeln!(out, "{message}");
                emit_output(&format!("{message}\n"));
            }
            out
        }
        Err(diags) => {
            let mut out = String::new();
            for diag in diags {
                let _ = writeln!(
                    out,
                    "{}:{}: {} [{}]",
                    diag.line, diag.column, diag.message, diag.code
                );
            }
            out
        }
    }
}

#[wasm_bindgen]
pub fn repl_init() {
    repl_buffer().lock().unwrap().clear();
}

#[wasm_bindgen]
pub fn repl_eval(line: &str) -> String {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed == ".clear" {
        repl_buffer().lock().unwrap().clear();
        return "Environment cleared.".to_string();
    }

    let mut buffer = repl_buffer().lock().unwrap();
    buffer.push_str(line);
    buffer.push('\n');

    match ash_next::parse_source(&buffer) {
        Ok(_) => match ash_next::run_source(&buffer, None) {
            Ok(report) => {
                let mut out = String::new();
                for line in &report.stdout {
                    let _ = writeln!(out, "{line}");
                }
                if let Some(failure) = report.failure {
                    let _ = writeln!(out, "Error [{}]: {}", failure.kind, failure.reason);
                }
                out
            }
            Err(diags) => diags
                .iter()
                .map(|diag| {
                    format!(
                        "{}:{}: {} [{}]",
                        diag.line, diag.column, diag.message, diag.code
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        },
        Err(diag) => format!(
            "parse error at {}:{}: {}",
            diag.line, diag.column, diag.message
        ),
    }
}
