use serde_json::Value as JsonValue;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: ash [parse|check|run|graph] <file> [options]  (default: run)");
        process::exit(2);
    }
    let commands = ["parse", "check", "run", "graph"];
    let (command, path_arg, extra_start) = if commands.contains(&args[1].as_str()) {
        if args.len() < 3 {
            eprintln!("usage: ash <{}> <file> [options]", args[1]);
            process::exit(2);
        }
        (args[1].as_str(), args[2].as_str(), 3)
    } else if args[1].starts_with('-') {
        eprintln!("usage: ash [parse|check|run|graph] <file> [options]  (default: run)");
        process::exit(2);
    } else {
        ("run", args[1].as_str(), 2)
    };
    let path = Path::new(path_arg);
    let extra: Vec<String> = args.iter().skip(extra_start).cloned().collect();

    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(err) => {
            eprintln!("failed to read {}: {err}", path.display());
            process::exit(2);
        }
    };

    match command {
        "parse" => match ash_next::parse_source(&source) {
            Ok(_) => println!("ok"),
            Err(diag) => {
                eprintln!(
                    "{}:{}: {} [{}]",
                    diag.line, diag.column, diag.message, diag.code
                );
                process::exit(1);
            }
        },
        "check" => match ash_next::check_file(path) {
            Ok(_) => {
                if has_flag(&extra, "--json") {
                    println!("[]");
                } else {
                    println!("ok");
                }
            }
            Err(diags) => {
                if has_flag(&extra, "--json") {
                    let value: Vec<JsonValue> = diags
                        .iter()
                        .map(|d| {
                            serde_json::json!({
                                "code": d.code,
                                "message": d.message,
                                "line": d.line,
                                "column": d.column,
                            })
                        })
                        .collect();
                    println!("{}", serde_json::to_string(&value).unwrap());
                } else {
                    for diag in diags {
                        eprintln!(
                            "{}:{}: {} [{}]",
                            diag.line, diag.column, diag.message, diag.code
                        );
                    }
                }
                process::exit(1);
            }
        },
        "graph" => match ash_next::graph_file(path) {
            Ok(graph) => {
                if extra.iter().any(|arg| arg == "dot")
                    || flag_value(&extra, "--format").as_deref() == Some("dot")
                {
                    match ash_next::check_file(path) {
                        Ok(file) => println!("{}", ash_next::build_graph(&file).to_dot()),
                        Err(diags) => {
                            print_diags(&diags);
                            process::exit(1);
                        }
                    }
                } else {
                    println!("{}", serde_json::to_string_pretty(&graph).unwrap());
                }
            }
            Err(diags) => {
                print_diags(&diags);
                process::exit(1);
            }
        },
        "run" => {
            let mut options = ash_next::RunOptions::default();
            if let Some(input_arg) = flag_value(&extra, "--input") {
                match load_inputs(&input_arg) {
                    Ok(map) => options.inputs = Some(map),
                    Err(message) => {
                        eprintln!("{message}");
                        process::exit(2);
                    }
                }
            }
            options.events_path = flag_value(&extra, "--events").map(PathBuf::from);
            options.state_path = flag_value(&extra, "--state").map(PathBuf::from);
            options.resume_path = flag_value(&extra, "--resume").map(PathBuf::from);
            options.force_resume = has_flag(&extra, "--force");
            options.interrupt_after = flag_value(&extra, "--interrupt-after")
                .and_then(|value| value.parse::<usize>().ok());
            options.abort_after = flag_value(&extra, "--abort-after")
                .and_then(|value| value.parse::<usize>().ok());
            options.master = match flag_optional_value(&extra, "--master") {
                Some(Some(value)) => Some(value),
                Some(None) => Some("9877".to_string()),
                None => None,
            };
            options.telemetry_file = flag_value(&extra, "--telemetry-file").map(PathBuf::from);
            options.telemetry_filter = flag_value(&extra, "--telemetry-filter");
            options.telemetry_payload = has_flag(&extra, "--telemetry-payload");
            options.telemetry_max_size_mb = flag_value(&extra, "--telemetry-max-size-mb")
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(0);
            options.telemetry_max_files = flag_value(&extra, "--telemetry-max-files")
                .and_then(|value| value.parse::<u32>().ok())
                .unwrap_or(0);
            options.instance_id = flag_value(&extra, "--instance-id");
            options.workflow_path = flag_value(&extra, "--workflow-path");

            match ash_next::run_file_with_options(path, options) {
                Ok(report) => {
                    for line in &report.stdout {
                        println!("{line}");
                    }
                    if let Some(failure) = report.failure {
                        eprintln!("{}", failure.reason);
                        process::exit(1);
                    }
                    if report.aborted {
                        process::exit(130);
                    }
                    if report.interrupted {
                        process::exit(3);
                    }
                }
                Err(diags) => {
                    print_diags(&diags);
                    process::exit(1);
                }
            }
        }
        other => {
            eprintln!("unknown command `{other}`");
            process::exit(2);
        }
    }
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|arg| arg == flag)
}

fn flag_optional_value(args: &[String], flag: &str) -> Option<Option<String>> {
    let mut index = 0;
    while index < args.len() {
        if args[index] == flag {
            let next = args.get(index + 1);
            return match next {
                Some(value) if !value.starts_with('-') => Some(Some(value.clone())),
                _ => Some(None),
            };
        }
        if let Some(rest) = args[index].strip_prefix(&format!("{flag}=")) {
            return Some(Some(rest.to_string()));
        }
        index += 1;
    }
    None
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut index = 0;
    while index < args.len() {
        if args[index] == flag {
            return args.get(index + 1).cloned();
        }
        if let Some(rest) = args[index].strip_prefix(&format!("{flag}=")) {
            return Some(rest.to_string());
        }
        index += 1;
    }
    None
}

fn load_inputs(arg: &str) -> Result<serde_json::Map<String, JsonValue>, String> {
    let raw = if let Some(file) = arg.strip_prefix('@') {
        fs::read_to_string(file).map_err(|err| format!("failed to read input file {file}: {err}"))?
    } else if arg.trim_start().starts_with('{') {
        arg.to_string()
    } else {
        fs::read_to_string(arg).map_err(|err| format!("failed to read input file {arg}: {err}"))?
    };
    let value: JsonValue =
        serde_json::from_str(&raw).map_err(|err| format!("invalid input JSON: {err}"))?;
    value
        .as_object()
        .cloned()
        .ok_or_else(|| "input JSON must be an object".to_string())
}

fn print_diags(diags: &[ash_next::Diagnostic]) {
    for diag in diags {
        eprintln!(
            "{}:{}: {} [{}]",
            diag.line, diag.column, diag.message, diag.code
        );
    }
}
