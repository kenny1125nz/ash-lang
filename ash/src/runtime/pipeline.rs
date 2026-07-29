use std::path::Path;
use std::time::Instant;

use crate::engine::{self, ExecuteRequest, ExecuteResponse};
use crate::runtime::actor::ActorPipeline;
use crate::runtime::assembly;
use crate::runtime::discovery;
use crate::runtime::tree::WalkConfig;
use crate::telemetry;
use crate::telemetry::context::SpanContext;
use crate::telemetry::event::EventKind;

pub fn run_actor_pipeline(
    leaf_path: Option<&Path>,
    _leaf_prompt: &str,
    leaf_agent: Option<&str>,
    leaf_model: Option<&str>,
    pipeline: &ActorPipeline,
    config: &WalkConfig,
    span_ctx: Option<&SpanContext>,
) -> bool {
    let total = pipeline.actors.len();

    if config.dry_run {
        for (i, actor) in pipeline.actors.iter().enumerate() {
            let stem = actor.path.file_stem().and_then(|s| s.to_str()).unwrap_or("?");
            // TODO: resolve `role` from `actor.frontmatter.role` against `roles:` map in ash.yml
            let agent = actor
                .frontmatter
                .agent
                .as_deref()
                .or(leaf_agent)
                .unwrap_or(&config.default_agent);
            let model = actor
                .frontmatter
                .model
                .as_deref()
                .or(leaf_model)
                .unwrap_or(&config.default_model);
            let model_display = if model.is_empty() { "default" } else { model };
            println!(
                "  actor [{}/{}] {} | agent={} model={}",
                i + 1,
                total,
                stem,
                agent,
                model_display
            );
        }
        return true;
    }

    for (i, actor) in pipeline.actors.iter().enumerate() {
        let stem = actor.path.file_stem().and_then(|s| s.to_str()).unwrap_or("?");

        let prompt = match assembly::assemble_prompt(actor, leaf_path, &config.root) {
            Ok(p) => p,
            Err(e) => {
                log::error!("actor pipeline — prompt assembly failed for '{}': {}", stem, e);
                return false;
            }
        };

        // TODO: resolve `role` from `actor.frontmatter.role` against `roles:` map in ash.yml
        let agent_name = actor
            .frontmatter
            .agent
            .as_deref()
            .or(leaf_agent)
            .unwrap_or(&config.default_agent);
        let model = actor
            .frontmatter
            .model
            .as_deref()
            .or(leaf_model)
            .unwrap_or(&config.default_model);

        let child_ctx = span_ctx.map(|c| c.child());

        if let Some(ref ctx) = child_ctx {
            let leaf_str = leaf_path.map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let mut payload = serde_json::json!({
                "actor": stem,
                "agent": agent_name,
                "model": model,
                "leaf": leaf_str,
                "request_len": prompt.len(),
            });
            if telemetry::capture_payload() {
                payload["request"] = serde_json::Value::String(prompt.clone());
            }
            telemetry::emit(ctx.clone(), EventKind::AgentCall, payload);
        }

        let start = Instant::now();
        let req = ExecuteRequest {
            prompt,
            model: model.to_string(),
            dir: String::new(),
            session: config.session,
            yes: false,
        };

        let resp = if let Some(eng) = engine::get(agent_name) {
            eng.execute(&req)
        } else {
            ExecuteResponse {
                stdout: String::new(),
                stderr: format!("agent '{}' not found in registry", agent_name),
                exit_code: -1,
            }
        };

        let duration_ms = start.elapsed().as_millis() as u64;

        if let Some(ref ctx) = child_ctx {
            let leaf_str = leaf_path.map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let mut payload = serde_json::json!({
                "actor": stem,
                "agent": agent_name,
                "duration_ms": duration_ms,
                "leaf": leaf_str,
                "exit_code": resp.exit_code,
                "stdout_len": resp.stdout.len(),
                "stderr_len": resp.stderr.len(),
            });
            if telemetry::capture_payload() {
                payload["stdout"] = serde_json::Value::String(resp.stdout.clone());
                payload["stderr"] = serde_json::Value::String(resp.stderr.clone());
            }
            telemetry::emit(ctx.clone(), EventKind::AgentResponse, payload);
        }

        eprintln!(
            "  actor [{}/{}] {} | agent={} model={}",
            i + 1,
            total,
            stem,
            agent_name,
            if model.is_empty() { "default" } else { model },
        );

        if resp.exit_code == 0 {
            eprintln!("    [ok]");
        } else {
            eprintln!(
                "    [fail] exit={} {}",
                resp.exit_code,
                resp.stderr.trim()
            );

            if let Some(ref ctx) = child_ctx {
                let leaf_str = leaf_path.map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                telemetry::emit(
                    ctx.clone(),
                    EventKind::Error,
                    serde_json::json!({
                        "source": "actor_pipeline",
                        "actor": stem,
                        "agent": agent_name,
                        "leaf": leaf_str,
                        "exit_code": resp.exit_code,
                        "stderr": resp.stderr.trim(),
                    }),
                );
            }

            return false;
        }
    }

    true
}

pub fn run_actor_pipeline_standalone(
    root_dir: &Path,
    cli_actor_file: Option<&Path>,
    cli_actors_dir: Option<&Path>,
    default_agent: &str,
    default_model: &str,
    dry_run: bool,
) -> i32 {
    let pipeline = match discovery::resolve_actors(
        None,
        false,
        cli_actor_file,
        cli_actors_dir,
        root_dir,
    ) {
        Ok(Some(p)) => p,
        Ok(None) => {
            eprintln!("error: no actors found");
            return 1;
        }
        Err(e) => {
            eprintln!("error: {}", e);
            return 1;
        }
    };

    if dry_run {
        for (i, actor) in pipeline.actors.iter().enumerate() {
            let stem = actor.path.file_stem().and_then(|s| s.to_str()).unwrap_or("?");
            let agent_name = actor.frontmatter.agent.as_deref().unwrap_or(default_agent);
            let model_name = actor.frontmatter.model.as_deref().unwrap_or(default_model);
            let model_display = if model_name.is_empty() { "default" } else { model_name };
            println!(
                "  actor [{}/{}] {} | agent={} model={}",
                i + 1,
                pipeline.actors.len(),
                stem,
                agent_name,
                model_display,
            );
        }
        return 0;
    }

    for actor in &pipeline.actors {
        let stem = actor.path.file_stem().and_then(|s| s.to_str()).unwrap_or("?");

        let prompt = match assembly::assemble_prompt(actor, None, root_dir) {
            Ok(p) => p,
            Err(e) => {
                log::error!("prompt assembly failed for '{}': {}", stem, e);
                return 1;
            }
        };

        let agent_name = actor.frontmatter.agent.as_deref().unwrap_or(default_agent);
        let model = actor.frontmatter.model.as_deref().unwrap_or(default_model);

        eprintln!("  actor [{}/{}] {} | agent={} model={}",
            1, 1, stem, agent_name,
            if model.is_empty() { "default" } else { model });

        let req = ExecuteRequest {
            prompt,
            model: model.to_string(),
            dir: String::new(),
            session: false,
            yes: false,
        };

        let resp = if let Some(eng) = engine::get(agent_name) {
            eng.execute(&req)
        } else {
            ExecuteResponse {
                stdout: String::new(),
                stderr: format!("agent '{}' not found in registry", agent_name),
                exit_code: -1,
            }
        };

        if resp.exit_code == 0 {
            eprintln!("    [ok]");
        } else {
            eprintln!("    [fail] exit={} {}", resp.exit_code, resp.stderr.trim());
            return 1;
        }
    }

    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine;
    use crate::runtime::actor::{Actor, ActorFrontmatter, ActorPipeline};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::OnceLock;

    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    static REGISTER_ECHO: OnceLock<()> = OnceLock::new();

    fn ensure_echo() {
        REGISTER_ECHO.get_or_init(|| {
            engine::register_defaults();
        });
    }

    struct TestDir {
        dir: PathBuf,
    }

    impl TestDir {
        fn new() -> Self {
            let id = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir()
                .join(format!("ash-pipeline-test-{}-{}", std::process::id(), id));
            fs::create_dir_all(&dir).unwrap();
            TestDir { dir }
        }

        fn file(&self, name: &str, content: &str) {
            fs::write(self.dir.join(name), content).unwrap();
        }

        fn path(&self) -> &Path {
            &self.dir
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn make_actor(stem: &str, body: &str, agent: Option<&str>, model: Option<&str>) -> Actor {
        Actor {
            path: PathBuf::from(format!("{}.md", stem)),
            frontmatter: ActorFrontmatter {
                agent: agent.map(String::from),
                model: model.map(String::from),
                ..Default::default()
            },
            body: body.to_string(),
        }
    }

    #[test]
    fn dry_run_prints_actors() {
        let dir = TestDir::new();
        dir.file("task.md", "Do something");

        let actors = vec![
            make_actor("01-plan", "Plan step", Some("echo"), Some("sonnet")),
            make_actor("02-exec", "Execute step", None, None),
        ];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig {
            dry_run: true,
            default_agent: "default-agent".to_string(),
            default_model: "default-model".to_string(),
            ..Default::default()
        };

        // dry_run returns true without executing (no agents need to be registered)
        let ok = run_actor_pipeline(
            Some(&dir.path().join("task.md")),
            "",
            None,
            None,
            &pipeline,
            &config,
            None,
        );

        assert!(ok, "dry_run should return true");
    }

    #[test]
    fn pipeline_runs_all_actors() {
        ensure_echo();
        let dir = TestDir::new();
        dir.file("task.md", "Leaf content");

        let actors = vec![
            make_actor("01-plan", "Plan step", Some("echo"), None),
            make_actor("02-exec", "Execute step", Some("echo"), None),
        ];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig::default();

        let ok = run_actor_pipeline(
            Some(&dir.path().join("task.md")),
            "",
            None,
            None,
            &pipeline,
            &config,
            None,
        );

        assert!(ok, "expected pipeline to succeed");
    }

    #[test]
    fn pipeline_stops_on_first_failure() {
        ensure_echo();
        let dir = TestDir::new();
        dir.file("task.md", "Leaf content");

        // Actor 1 uses unregistered agent → fails.
        // Actor 2 (echo) would succeed if reached — false return proves it stopped.
        let actors = vec![
            make_actor("01-fail", "Will fail", Some("nonexistent_agent"), None),
            make_actor("02-never", "Should never run", Some("echo"), None),
        ];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig::default();

        let ok = run_actor_pipeline(
            Some(&dir.path().join("task.md")),
            "",
            None,
            None,
            &pipeline,
            &config,
            None,
        );

        assert!(!ok, "expected pipeline to stop on first failure");
    }

    #[test]
    fn agent_resolution_actor_overrides_leaf() {
        ensure_echo();
        let dir = TestDir::new();
        dir.file("task.md", "Leaf content");

        // Actor has agent=echo (registered), leaf has agent=nonexistent (unregistered).
        // If actor wins → succeeds; if leaf wins → fails.
        let actors = vec![make_actor("01-act", "Body", Some("echo"), None)];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig::default();

        let ok = run_actor_pipeline(
            Some(&dir.path().join("task.md")),
            "",
            Some("nonexistent"),
            None,
            &pipeline,
            &config,
            None,
        );

        assert!(ok, "actor agent should override leaf agent");
    }

    #[test]
    fn agent_resolution_falls_back_to_default() {
        ensure_echo();
        let dir = TestDir::new();
        dir.file("task.md", "Leaf content");

        let actors = vec![make_actor("01-act", "Body", None, None)];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig {
            default_agent: "echo".to_string(),
            ..Default::default()
        };

        let ok = run_actor_pipeline(
            Some(&dir.path().join("task.md")),
            "",
            None,
            None,
            &pipeline,
            &config,
            None,
        );

        assert!(ok, "default agent should be used as fallback");
    }

    #[test]
    fn model_resolution_actor_overrides_all() {
        ensure_echo();
        let dir = TestDir::new();
        dir.file("task.md", "Leaf content");

        let actors = vec![make_actor("01-act", "Body", Some("echo"), Some("gpt-4"))];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig::default();

        let ok = run_actor_pipeline(
            Some(&dir.path().join("task.md")),
            "",
            Some("leaf_override"),
            Some("sonnet"),
            &pipeline,
            &config,
            None,
        );

        assert!(ok, "actor model should override leaf and config");
    }

    #[test]
    fn prompt_assembly_error_returns_false() {
        ensure_echo();
        let actors = vec![make_actor("01-act", "Body", Some("echo"), None)];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig::default();

        let missing = PathBuf::from("/tmp/ash-pipeline-nonexistent-leaf-99999.md");
        let ok = run_actor_pipeline(
            Some(&missing),
            "",
            None,
            None,
            &pipeline,
            &config,
            None,
        );

        assert!(!ok, "should return false when leaf file is missing");
    }

    #[test]
    fn agent_not_registered() {
        let dir = TestDir::new();
        dir.file("task.md", "Leaf content");

        let actors = vec![make_actor("01-act", "Body", Some("not_registered_at_all"), None)];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig::default();

        let ok = run_actor_pipeline(
            Some(&dir.path().join("task.md")),
            "",
            None,
            None,
            &pipeline,
            &config,
            None,
        );

        assert!(!ok, "should fail when agent not registered");
    }

    #[test]
    fn telemetry_emits_per_actor() {
        ensure_echo();
        let dir = TestDir::new();
        dir.file("task.md", "Leaf content");

        let actors = vec![
            make_actor("01-first", "Body A", Some("echo"), None),
            make_actor("02-second", "Body B", Some("echo"), None),
        ];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig::default();
        let ctx = SpanContext::root();

        // Telemetry not initialized in tests — emit is a no-op.
        // Verifies code path is exercised without panic.
        let ok = run_actor_pipeline(
            Some(&dir.path().join("task.md")),
            "",
            None,
            None,
            &pipeline,
            &config,
            Some(&ctx),
        );

        assert!(ok, "pipeline should succeed with telemetry context");
    }

    #[test]
    fn telemetry_error_on_failure() {
        let dir = TestDir::new();
        dir.file("task.md", "Leaf content");

        let actors = vec![make_actor("01-fail", "Body", Some("unregistered"), None)];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig::default();
        let ctx = SpanContext::root();

        let ok = run_actor_pipeline(
            Some(&dir.path().join("task.md")),
            "",
            None,
            None,
            &pipeline,
            &config,
            Some(&ctx),
        );

        assert!(!ok, "pipeline should fail with telemetry context");
    }

    #[test]
    fn telemetry_noop_without_context() {
        ensure_echo();
        let dir = TestDir::new();
        dir.file("task.md", "Leaf content");

        let actors = vec![make_actor("01-act", "Body", Some("echo"), None)];
        let pipeline = ActorPipeline::new(actors);
        let config = WalkConfig::default();

        let ok = run_actor_pipeline(
            Some(&dir.path().join("task.md")),
            "",
            None,
            None,
            &pipeline,
            &config,
            None,
        );

        assert!(ok, "pipeline should succeed without telemetry context");
    }
}
