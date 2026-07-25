# Phase 4: Pipeline Executor

## Workspace

Same as Phase 1 — working directory is the repo root. The ash crate source lives at `ash/ash/src/runtime/`. **Do not use absolute paths for any file operation.**

## Context

Step 4 of 5. Phases 1–3 provide actor parsing, section extraction, and prompt assembly.

This task implements the core loop: for a given leaf node `Task`, run the resolved actor pipeline sequentially. Each actor assembles its prompt, resolves its agent and model, and executes through the existing engine. The last actor's result is the task result. If any actor fails, the pipeline stops — no further actors are run.

No discovery or CLI integration yet — just the executor function, callable once wired in (Phase 5).

## Task

### 1. Create the pipeline module

Create `ash/ash/src/runtime/pipeline.rs` with:

`fn run_actor_pipeline(leaf_path: &Path, leaf_prompt: &str, leaf_agent: Option<&str>, leaf_model: Option<&str>, pipeline: &ActorPipeline, config: &WalkConfig) -> bool`

Behaviour:
- If `config.dry_run` is true: print each actor's file stem, agent, and model. Return `true`.
- For each actor in `pipeline.actors`, in order:
  1. **Assemble prompt** via `assembly::assemble_prompt(actor, leaf_path)`. On error, log and return `false`.
  2. **Resolve agent**: actor frontmatter `agent` > leaf frontmatter > `config.default_agent`.
  3. **Resolve model**: actor frontmatter `model` > leaf frontmatter > `config.default_model`.
  4. **Execute** via `engine::get(agent).execute(&ExecuteRequest { prompt, model, dir: "", session: config.session, yes: false })`.
  5. Print stdout/stderr from the response.
  6. If `exit_code != 0`, log failure and return `false`.
- If all actors succeed, return `true`.

**Role resolution**: If `actor.frontmatter.role` is set instead of `agent`, resolve it against the `roles:` map in `ash.yml`. If you can wire this up cleanly using the existing config module, do so. If it requires refactoring config loading that would expand scope, leave `role` parsed-but-inert and add a TODO comment. The `role` field is already in the data model from Phase 1.

### 2. Telemetry

Tree mode (`execute_md_task`) currently calls `engine.execute()` directly and emits **zero** telemetry — unlike ash script `do` calls which go through `eval_agent_call` and produce `AgentCall` / `AgentResponse` / `Error` events. The pipeline executor must fill this gap.

For each actor execution, emit three telemetry events using `crate::telemetry::emit()`:

**Before execution** — `EventKind::AgentCall`:
```
{ "actor": <actor_file_stem>, "agent": <resolved_agent>, "model": <resolved_model>,
  "leaf": <leaf_path>, "request_len": <prompt_len> }
```
Plus `"request": <full_prompt>` when `telemetry::capture_payload()` is true.

**After execution** — `EventKind::AgentResponse`:
```
{ "actor": <actor_file_stem>, "agent": <resolved_agent>, "duration_ms": <ms>,
  "leaf": <leaf_path>, "exit_code": <code>, "stdout_len": <n>, "stderr_len": <n> }
```
Plus `"stdout"` / `"stderr"` when payload capture is on.

**On failure** (exit != 0) — `EventKind::Error`:
```
{ "source": "actor_pipeline", "actor": <stem>, "agent": <agent>,
  "leaf": <leaf_path>, "exit_code": <code>, "stderr": <stderr> }
```

All three events share a child `SpanContext` derived from the evaluator's telemetry context (the pipeline executor receives the evaluator via its call site in Phase 5; for now, make the function accept an `Option<&SpanContext>` parameter or harden the signature so the caller can pass one). If no telemetry context is available, simply don't emit (do not panic).

The `actor` field carries the file stem (e.g. `02-assess`) so downstream tooling can filter by pipeline phase. The `leaf` field carries the leaf node path for traceability — this is **new** telemetry data currently absent from all existing events.

### 3. Register the module

Add `pub mod pipeline;` to `ash/ash/src/runtime/mod.rs`.

## Unit tests

Tests go in `ash/ash/src/runtime/pipeline.rs` under `#[cfg(test)] mod tests`. Mock agent registration is needed — use the existing `engine::register()` with the `echo` adapter.

| Test | What it verifies |
|---|---|
| `dry_run_prints_actors` | `dry_run = true` → prints actor info for each actor, returns `true`, does not execute |
| `pipeline_runs_all_actors` | 2 actors, both exit 0 → both run, returns `true`, output labelled `[1/2]`, `[2/2]` |
| `pipeline_stops_on_first_failure` | Actor 1 exits non-zero → Actor 2 is never executed, returns `false` |
| `agent_resolution_actor_overrides_leaf` | Actor has `agent: foo`, leaf has `agent: bar` → `foo` is used |
| `agent_resolution_falls_back_to_default` | No actor agent, no leaf agent → `config.default_agent` is used |
| `model_resolution_actor_overrides_all` | Actor sets model → that model is used regardless of leaf or config |
| `prompt_assembly_error_returns_false` | Leaf node file is missing/unreadable → returns `false`, no crash |
| `agent_not_registered` | Actor specifies an unregistered agent → returns `false` with clear stderr |
| `telemetry_emits_per_actor` | Each actor call produces `AgentCall` + `AgentResponse` events with `actor`, `leaf` fields |
| `telemetry_error_on_failure` | Actor exits non-zero → `Error` event emitted with `source: "actor_pipeline"` |
| `telemetry_noop_without_context` | No telemetry context provided → no emit calls, no panic |

## Acceptance

- `cargo build -p ash && cargo test -p ash` compiles and passes.

## Do NOT do

- Do not modify `tree.rs` or `main.rs`.
- Do not add CLI flags.
- Do not implement actor discovery or resolution (Phase 5).
- Do not wire `run_actor_pipeline` into the tree walker.
- Do not use absolute paths.
