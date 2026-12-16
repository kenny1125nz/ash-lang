use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn ash_files_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("ash"))
        .collect();
    files.sort();
    files
}

fn load_expectation(json_path: &Path) -> Value {
    let raw = fs::read_to_string(json_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", json_path.display()));
    serde_json::from_str(&raw)
        .unwrap_or_else(|err| panic!("{}: invalid JSON: {err}", json_path.display()))
}

#[test]
fn golden_corpus_is_well_formed() {
    let root = golden_dir();
    let phases = [
        ("check_ok", "check"),
        ("check_err", "check"),
        ("parse_err", "parse"),
        ("run", "run"),
        ("events", "events"),
        ("graph", "graph"),
        ("resume", "resume"),
    ];
    let mut total = 0usize;

    for (dir_name, expected_phase) in phases {
        let dir = root.join(dir_name);
        assert!(dir.is_dir(), "missing fixture directory {}", dir.display());
        let ashes = ash_files_in(&dir);
        assert!(!ashes.is_empty(), "no fixtures in {}", dir.display());

        for ash in &ashes {
            total += 1;
            let json_path = ash.with_extension("json");
            assert!(
                json_path.is_file(),
                "missing expectation {}",
                json_path.display()
            );
            let source = fs::read_to_string(ash).unwrap();
            let value = load_expectation(&json_path);

            assert_eq!(
                value["phase"].as_str(),
                Some(expected_phase),
                "{}",
                json_path.display()
            );
            let expect = value["expect"]
                .as_str()
                .unwrap_or_else(|| panic!("{}: missing expect", json_path.display()));

            match dir_name {
                "check_ok" => assert_eq!(expect, "ok", "{}", json_path.display()),
                "check_err" | "parse_err" => {
                    assert_eq!(expect, "error", "{}", json_path.display());
                    let diags = value["diagnostics"].as_array().unwrap_or_else(|| {
                        panic!("{}: diagnostics must be an array", json_path.display())
                    });
                    assert!(
                        !diags.is_empty(),
                        "{}: diagnostics must not be empty",
                        json_path.display()
                    );
                    let line_count = source.lines().count() as u64;
                    for diag in diags {
                        let code = diag["code"].as_str().unwrap_or_else(|| {
                            panic!("{}: diagnostic missing code", json_path.display())
                        });
                        assert!(!code.is_empty());
                        if let Some(line) = diag.get("line").and_then(|l| l.as_u64()) {
                            assert!(
                                line >= 1 && line <= line_count,
                                "{}: line {} out of range (1..={})",
                                json_path.display(),
                                line,
                                line_count
                            );
                        }
                    }
                }
                "run" => {
                    assert!(
                        expect == "ok" || expect == "error",
                        "{}",
                        json_path.display()
                    );
                    assert!(
                        value["stdout"].is_array(),
                        "{}: stdout must be an array",
                        json_path.display()
                    );
                    if expect == "error" {
                        assert_eq!(
                            value["exit_nonzero"].as_bool(),
                            Some(true),
                            "{}",
                            json_path.display()
                        );
                    }
                }
                "events" => {
                    assert_eq!(expect, "ok", "{}", json_path.display());
                    assert!(
                        value.get("events").is_some() || value.get("events_include").is_some(),
                        "{}: events fixture needs events or events_include",
                        json_path.display()
                    );
                }
                "graph" => {
                    assert!(value["nodes"].is_array(), "{}", json_path.display());
                    assert!(value["edges"].is_array(), "{}", json_path.display());
                }
                "resume" => {
                    assert_eq!(expect, "ok", "{}", json_path.display());
                    assert!(value["stdout"].is_array(), "{}", json_path.display());
                    assert!(value["interrupt_after"].is_u64(), "{}", json_path.display());
                }
                _ => unreachable!(),
            }
        }
    }

    assert!(total >= 40, "expected a broad corpus; got {total}");
}

#[test]
fn parse_error_fixtures_are_rejected() {
    let dir = golden_dir().join("parse_err");
    for ash in ash_files_in(&dir) {
        let source = fs::read_to_string(&ash).unwrap();
        let json_path = ash.with_extension("json");
        let value = load_expectation(&json_path);
        let expected_line = value["diagnostics"][0].get("line").and_then(|l| l.as_u64());

        match ash_next::parse_source(&source) {
            Ok(_) => panic!("{} should fail to parse", ash.display()),
            Err(diag) => {
                assert_eq!(diag.code, "E_PARSE", "{}", ash.display());
                if let Some(line) = expected_line {
                    assert_eq!(
                        diag.line as u64,
                        line,
                        "{}: diagnostic line",
                        ash.display()
                    );
                }
            }
        }
    }
}

#[test]
fn valid_fixtures_parse() {
    let root = golden_dir();
    for dir_name in ["check_ok", "check_err", "run"] {
        let dir = root.join(dir_name);
        for ash in ash_files_in(&dir) {
            let source = fs::read_to_string(&ash).unwrap();
            if let Err(diag) = ash_next::parse_source(&source) {
                panic!(
                    "{} failed to parse: {}:{} {} [{}]",
                    ash.display(),
                    diag.line,
                    diag.column,
                    diag.message,
                    diag.code
                );
            }
        }
    }
}

#[test]
fn check_ok_fixtures_pass() {
    let dir = golden_dir().join("check_ok");
    for ash in ash_files_in(&dir) {
        if let Err(diags) = ash_next::check_file(&ash) {
            let rendered: Vec<String> = diags
                .iter()
                .map(|d| format!("{}:{} {} [{}]", d.line, d.column, d.message, d.code))
                .collect();
            panic!(
                "{} failed check:\n{}",
                ash.display(),
                rendered.join("\n")
            );
        }
    }
}

#[test]
fn check_error_fixtures_match_diagnostics() {
    let dir = golden_dir().join("check_err");
    for ash in ash_files_in(&dir) {
        let json_path = ash.with_extension("json");
        let value = load_expectation(&json_path);
        let expected = value["diagnostics"].as_array().unwrap();

        let actual = match ash_next::check_file(&ash) {
            Ok(_) => panic!("{} should fail check", ash.display()),
            Err(diags) => diags,
        };

        assert_eq!(
            actual.len(),
            expected.len(),
            "{}: diagnostic count; actual: {:?}",
            ash.display(),
            actual
        );
        for (exp, act) in expected.iter().zip(actual.iter()) {
            assert_eq!(
                exp["code"].as_str(),
                Some(act.code.as_str()),
                "{}: diagnostic code",
                ash.display()
            );
            if let Some(line) = exp.get("line").and_then(|l| l.as_u64()) {
                assert_eq!(
                    line, act.line as u64,
                    "{}: diagnostic line for {}",
                    ash.display(),
                    act.code
                );
            }
        }
    }
}

#[test]
fn run_fixtures_check_ok() {
    let dir = golden_dir().join("run");
    for ash in ash_files_in(&dir) {
        if let Err(diags) = ash_next::check_file(&ash) {
            let rendered: Vec<String> = diags
                .iter()
                .map(|d| format!("{}:{} {} [{}]", d.line, d.column, d.message, d.code))
                .collect();
            panic!(
                "{} failed check:\n{}",
                ash.display(),
                rendered.join("\n")
            );
        }
    }
}

#[test]
fn run_fixtures_execute() {
    let dir = golden_dir().join("run");
    for ash in ash_files_in(&dir) {
        let json_path = ash.with_extension("json");
        let value = load_expectation(&json_path);
        let expect = value["expect"].as_str().unwrap();

        let report = match value.get("inputs").and_then(|v| v.as_object()) {
            Some(inputs) => ash_next::run_file_with_inputs(&ash, inputs),
            None => ash_next::run_file(&ash),
        };
        let report = match report {
            Ok(report) => report,
            Err(diags) => {
                let rendered: Vec<String> = diags
                    .iter()
                    .map(|d| format!("{}:{} {} [{}]", d.line, d.column, d.message, d.code))
                    .collect();
                panic!("{} failed check before run:\n{}", ash.display(), rendered.join("\n"));
            }
        };

        let expected_stdout: Vec<String> = value["stdout"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();

        assert_eq!(
            report.stdout,
            expected_stdout,
            "{}: stdout",
            ash.display()
        );

        match expect {
            "ok" => assert!(
                report.failure.is_none(),
                "{}: expected success, got {:?}",
                ash.display(),
                report.failure
            ),
            "error" => {
                let failure = report
                    .failure
                    .unwrap_or_else(|| panic!("{}: expected failure", ash.display()));
                assert_eq!(value["exit_nonzero"].as_bool(), Some(true));
                if let Some(kind) = value["failure_kind"].as_str() {
                    assert_eq!(
                        failure.kind, kind,
                        "{}: failure kind",
                        ash.display()
                    );
                }
                if let Some(needle) = value["stderr_contains"].as_str() {
                    assert!(
                        failure.reason.contains(needle),
                        "{}: failure reason {:?} does not contain {:?}",
                        ash.display(),
                        failure.reason,
                        needle
                    );
                }
                if let Some(needles) = value["stderr_contains_all"].as_array() {
                    for needle in needles {
                        let needle = needle.as_str().unwrap();
                        assert!(
                            failure.reason.contains(needle),
                            "{}: failure reason {:?} does not contain {:?}",
                            ash.display(),
                            failure.reason,
                            needle
                        );
                    }
                }
            }
            other => panic!("{}: unexpected expect {other}", ash.display()),
        }
    }
}

#[test]
fn event_fixtures_match() {
    let dir = golden_dir().join("events");
    for ash in ash_files_in(&dir) {
        let json_path = ash.with_extension("json");
        let value = load_expectation(&json_path);
        let report = match ash_next::run_file(&ash) {
            Ok(report) => report,
            Err(diags) => panic!("{} failed check: {:?}", ash.display(), diags),
        };
        assert!(report.failure.is_none(), "{} failed", ash.display());

        let expected_stdout: Vec<String> = value["stdout"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        assert_eq!(report.stdout, expected_stdout, "{}: stdout", ash.display());

        let actual_names: Vec<String> = report
            .events
            .iter()
            .map(|e| e["event"].as_str().unwrap_or("").to_string())
            .collect();
        if let Some(expected) = value.get("events").and_then(|v| v.as_array()) {
            let expected: Vec<String> = expected
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect();
            assert_eq!(actual_names, expected, "{}: events", ash.display());
        }
        if let Some(includes) = value.get("events_include").and_then(|v| v.as_array()) {
            for needle in includes {
                let needle = needle.as_str().unwrap();
                assert!(
                    actual_names.iter().any(|name| name == needle),
                    "{}: missing event {needle}; got {:?}",
                    ash.display(),
                    actual_names
                );
            }
        }
    }
}

#[test]
fn graph_fixtures_match() {
    let dir = golden_dir().join("graph");
    for ash in ash_files_in(&dir) {
        let json_path = ash.with_extension("json");
        let value = load_expectation(&json_path);
        let actual = match ash_next::graph_file(&ash) {
            Ok(actual) => actual,
            Err(diags) => panic!("{} failed: {:?}", ash.display(), diags),
        };
        assert_eq!(actual["nodes"], value["nodes"], "{}: nodes", ash.display());
        assert_eq!(actual["edges"], value["edges"], "{}: edges", ash.display());
    }
}

#[test]
fn resume_fixtures_match() {
    use ash_next::RunOptions;
    let dir = golden_dir().join("resume");
    for ash in ash_files_in(&dir) {
        let json_path = ash.with_extension("json");
        let value = load_expectation(&json_path);
        let interrupt_after = value["interrupt_after"].as_u64().unwrap() as usize;
        let expected_first: Vec<String> = value["first_stdout"]
            .as_array()
            .map(|arr| arr.iter().map(|v| v.as_str().unwrap().to_string()).collect())
            .unwrap_or_default();
        let expected_stdout: Vec<String> = value["stdout"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();

        let state_path = std::env::temp_dir().join(format!(
            "ash_next_resume_{}_{}.json",
            ash.file_stem().and_then(|s| s.to_str()).unwrap_or("case"),
            std::process::id()
        ));
        let _ = std::fs::remove_file(&state_path);

        let first = ash_next::run_file_with_options(
            &ash,
            RunOptions {
                state_path: Some(state_path.clone()),
                interrupt_after: Some(interrupt_after),
                ..Default::default()
            },
        )
        .unwrap_or_else(|e| panic!("{} failed first run: {:?}", ash.display(), e));
        assert!(first.failure.is_none(), "{}: first run failure", ash.display());
        assert!(first.interrupted, "{}: first run should interrupt", ash.display());
        assert_eq!(first.stdout, expected_first, "{}: first stdout", ash.display());
        assert!(state_path.exists(), "{}: state file not written", ash.display());

        let second = ash_next::run_file_with_options(
            &ash,
            RunOptions {
                resume_path: Some(state_path.clone()),
                ..Default::default()
            },
        )
        .unwrap_or_else(|e| panic!("{} failed resume: {:?}", ash.display(), e));
        assert!(second.failure.is_none(), "{}: resume failure: {:?}", ash.display(), second.failure);
        assert!(!second.interrupted, "{}: resume should finish", ash.display());
        assert_eq!(second.stdout, expected_stdout, "{}: resume stdout", ash.display());

        // Source/contract pinning: modifying source refuses resume without force.
        let changed_path = std::env::temp_dir().join(format!(
            "ash_next_changed_{}_{}.ash",
            ash.file_stem().and_then(|s| s.to_str()).unwrap_or("case"),
            std::process::id()
        ));
        let mut changed_source = std::fs::read_to_string(&ash).unwrap();
        changed_source.push_str("\n# changed after run\n");
        std::fs::write(&changed_path, changed_source).unwrap();
        let refused = ash_next::run_file_with_options(
            &changed_path,
            RunOptions {
                resume_path: Some(state_path.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        let failure = refused.failure.expect("changed source should refuse resume");
        assert!(
            failure.reason.contains("changed"),
            "{}: refusal reason {:?}",
            ash.display(),
            failure.reason
        );

        let _ = std::fs::remove_file(&state_path);
        let _ = std::fs::remove_file(&changed_path);
    }
}
