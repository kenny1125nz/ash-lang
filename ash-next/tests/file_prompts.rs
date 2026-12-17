use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn unique_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ash_file_prompt_{}_{}_{}",
        name,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn inline_do_and_task_instruct_files_interpolate_scope() {
    let dir = unique_dir("scope");
    fs::write(dir.join("do.md"), "inline for {name}").unwrap();
    fs::write(dir.join("instruct.md"), "task for {name}").unwrap();
    let ash_path = dir.join("main.ash");
    fs::write(
        &ash_path,
        r#"
task greet(name: text) -> text {
  instruct @instruct.md
}

flow main() {
  name = "Ash"
  first = do @do.md with echo -> text
  second = greet(name)
  print "do={first}"
  print "task={second}"
}
"#,
    )
    .unwrap();

    let report = ash_next::run_file(&ash_path).unwrap();
    assert!(report.failure.is_none(), "{:?}", report.failure);
    assert_eq!(
        report.stdout,
        vec!["do=inline for Ash", "task=task for Ash"]
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn retry_file_interpolates_scope_and_feedback() {
    let dir = unique_dir("retry");
    let log_path = dir.join("prompts.log");
    let script_path = dir.join("agent.sh");
    fs::write(
        &script_path,
        format!(
            "#!/bin/sh\nprintf '%s\\n---\\n' \"$1\" >> '{}'\necho 'nope' >&2\nexit 1\n",
            log_path.display()
        ),
    )
    .unwrap();
    let mut perms = fs::metadata(&script_path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&script_path, perms).unwrap();
    fs::write(
        dir.join("retry.md"),
        "Retry for {name}. Feedback was: {feedback}",
    )
    .unwrap();
    let ash_path = dir.join("main.ash");
    fs::write(
        &ash_path,
        format!(
            r#"
agent fail {{
  cli "{}"
}}

task run-task(name: text) -> text {{
  with fail
  instruct "Initial {{name}}"
}} retry 1 with @retry.md

flow main() {{
  run-task("Ash")
}}
"#,
            script_path.display()
        ),
    )
    .unwrap();

    let report = ash_next::run_file(&ash_path).unwrap();
    assert!(report.failure.is_some());
    let log = fs::read_to_string(&log_path).unwrap();
    let attempts: Vec<&str> = log.split("\n---\n").filter(|s| !s.is_empty()).collect();
    assert_eq!(attempts.len(), 2, "{log}");
    assert_eq!(attempts[0], "Initial Ash");
    assert!(attempts[1].contains("Retry for Ash."), "{}", attempts[1]);
    assert!(attempts[1].contains("Feedback was:"), "{}", attempts[1]);
    assert!(!attempts[1].contains("{name}"), "{}", attempts[1]);
    assert!(!attempts[1].contains("{feedback}"), "{}", attempts[1]);
    let _ = fs::remove_dir_all(&dir);
}
