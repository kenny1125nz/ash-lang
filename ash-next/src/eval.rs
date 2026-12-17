use crate::ast::*;
use crate::checker::check_file;
use crate::diag::Diagnostic;
use crate::telemetry::{
    EventKind, NoopEmitter, SpanContext, TelemetryConfig, TelemetryEmitter, TelemetryEvent,
    STATE_ABORT, STATE_PAUSED,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;

fn monotonic_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::OnceLock;
        use std::time::Instant;
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
    }
}

fn elapsed_ms(start: f64) -> u64 {
    (monotonic_ms() - start).max(0.0) as u64
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Nothing,
    Bool(bool),
    Number(f64),
    Text(String),
    File(String),
    Dir(String),
    Word(String),
    List(Vec<Value>),
    Record(Vec<(String, Value)>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub kind: String,
    pub unit: String,
    pub step: String,
    pub reason: String,
}

impl Failure {
    pub fn failed(unit: &str, step: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            kind: "failed".to_string(),
            unit: unit.to_string(),
            step: step.into(),
            reason: reason.into(),
        }
    }

    pub fn invalid(unit: &str, step: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            kind: "invalid".to_string(),
            unit: unit.to_string(),
            step: step.into(),
            reason: reason.into(),
        }
    }

    pub fn timeout(unit: &str, step: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            kind: "timeout".to_string(),
            unit: unit.to_string(),
            step: step.into(),
            reason: reason.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RunReport {
    pub stdout: Vec<String>,
    pub events: Vec<serde_json::Value>,
    pub failure: Option<Failure>,
    pub interrupted: bool,
    pub aborted: bool,
}

impl RunReport {
    pub fn is_ok(&self) -> bool {
        self.failure.is_none()
    }
}

#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    pub inputs: Option<serde_json::Map<String, JsonValue>>,
    pub events_path: Option<PathBuf>,
    pub state_path: Option<PathBuf>,
    pub resume_path: Option<PathBuf>,
    pub interrupt_after: Option<usize>,
    pub abort_after: Option<usize>,
    pub force_resume: bool,
    pub master: Option<String>,
    pub telemetry_file: Option<PathBuf>,
    pub telemetry_filter: Option<String>,
    pub telemetry_payload: bool,
    pub telemetry_max_size_mb: u64,
    pub telemetry_max_files: u32,
    pub instance_id: Option<String>,
    pub workflow_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedState {
    source_hash: String,
    completed_step: usize,
    bindings: HashMap<String, Value>,
}

#[derive(Debug, Clone)]
struct ArgVal {
    name: Option<String>,
    value: Value,
}

#[derive(Debug, Clone, Default)]
struct ValEnv {
    scopes: Vec<HashMap<String, Value>>,
}

impl ValEnv {
    fn root() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    fn push(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn bind(&mut self, name: String, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, value);
        }
    }

    fn lookup(&self, name: &str) -> Option<Value> {
        for scope in self.scopes.iter().rev() {
            if let Some(value) = scope.get(name) {
                return Some(value.clone());
            }
        }
        None
    }
}

#[derive(Debug, Clone)]
enum Signal {
    Normal,
    Return(Option<Value>),
    Done,
    Next,
    Recover(Value),
    Aborted,
}

#[derive(Debug, Clone)]
enum HandlerOutcome {
    Recover(Value),
    Return(Option<Value>),
    Next,
    Done,
    Aborted,
    Propagate,
}

pub fn run_file(path: &Path) -> Result<RunReport, Vec<Diagnostic>> {
    let file = check_file(path)?;
    let base = path.parent().map(|p| p.to_path_buf());
    Ok(run_parsed(file, base, HashMap::new()))
}

pub fn run_source(source: &str, base: Option<&Path>) -> Result<RunReport, Vec<Diagnostic>> {
    let file = crate::checker::check_source(source, base)?;
    Ok(run_parsed(file, base.map(|p| p.to_path_buf()), HashMap::new()))
}

pub fn run_file_with_inputs(
    path: &Path,
    inputs: &serde_json::Map<String, JsonValue>,
) -> Result<RunReport, Vec<Diagnostic>> {
    run_file_with_options(
        path,
        RunOptions {
            inputs: Some(inputs.clone()),
            ..Default::default()
        },
    )
}

pub fn run_file_with_options(
    path: &Path,
    options: RunOptions,
) -> Result<RunReport, Vec<Diagnostic>> {
    let source = fs::read_to_string(path).map_err(|err| {
        vec![Diagnostic::new(
            "E_IO",
            format!("failed to read {}: {err}", path.display()),
            1,
            1,
        )]
    })?;
    let source_hash = fnv1a_hex(&source);

    let mut resize_failure = None;
    let resume_state = if let Some(resume_path) = &options.resume_path {
        match fs::read_to_string(resume_path) {
            Ok(raw) => match serde_json::from_str::<SavedState>(&raw) {
                Ok(state) => {
                    if state.source_hash != source_hash && !options.force_resume {
                        resize_failure = Some(Failure::failed(
                            "resume",
                            "resume",
                            "source or contracts changed; refusing resume",
                        ));
                        None
                    } else {
                        Some(state)
                    }
                }
                Err(err) => {
                    resize_failure = Some(Failure::failed(
                        "resume",
                        "resume",
                        format!("invalid saved state: {err}"),
                    ));
                    None
                }
            },
            Err(err) => {
                resize_failure = Some(Failure::failed(
                    "resume",
                    "resume",
                    format!("failed to read saved state: {err}"),
                ));
                None
            }
        }
    } else {
        None
    };
    if let Some(failure) = resize_failure {
        return Ok(RunReport {
            stdout: Vec::new(),
            events: Vec::new(),
            failure: Some(failure),
            interrupted: false,
            aborted: false,
        });
    }

    let file = check_file(path)?;
    let base = path.parent().map(|p| p.to_path_buf());
    let telemetry_enabled =
        options.telemetry_file.is_some() || options.master.is_some();
    let telemetry_config = if telemetry_enabled {
        Some(TelemetryConfig {
            file_path: options.telemetry_file.clone(),
            max_size_mb: if options.telemetry_max_size_mb == 0 {
                100
            } else {
                options.telemetry_max_size_mb
            },
            max_files: if options.telemetry_max_files == 0 {
                7
            } else {
                options.telemetry_max_files
            },
            filter: options.telemetry_filter.clone(),
            capture_payload: options.telemetry_payload,
            master_url: options.master.clone(),
            instance_id: options.instance_id.clone(),
            workflow_path: options
                .workflow_path
                .clone()
                .unwrap_or_else(|| path.display().to_string()),
        })
    } else {
        None
    };
    Ok(run_with_options(
        file,
        base,
        options.inputs.as_ref(),
        source_hash,
        options.state_path,
        resume_state,
        options.interrupt_after,
        options.abort_after,
        options.events_path,
        telemetry_config,
    ))
}

pub fn run_parsed(
    file: File,
    base: Option<PathBuf>,
    provided_inputs: HashMap<String, Value>,
) -> RunReport {
    let mut map = serde_json::Map::new();
    for (name, value) in provided_inputs {
        map.insert(name, value_to_json(&value));
    }
    run_with_options(
        file,
        base,
        Some(&map),
        String::new(),
        None,
        None,
        None,
        None,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_with_options(
    file: File,
    base: Option<PathBuf>,
    inputs: Option<&serde_json::Map<String, JsonValue>>,
    source_hash: String,
    state_path: Option<PathBuf>,
    resume_state: Option<SavedState>,
    interrupt_after: Option<usize>,
    abort_after: Option<usize>,
    events_path: Option<PathBuf>,
    telemetry_config: Option<TelemetryConfig>,
) -> RunReport {
    let mut runtime = Runtime::new(file, base);

    #[cfg(not(target_arch = "wasm32"))]
    let mut telemetry_runtime: Option<crate::telemetry::processor::TelemetryRuntime> = None;
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(config) = telemetry_config {
        match crate::telemetry::processor::Processor::create(config) {
            Ok(rt) => {
                runtime.telemetry = rt.emitter.clone();
                runtime.control_state = rt.control_state.clone();
                telemetry_runtime = Some(rt);
            }
            Err(err) => {
                eprintln!("warning: telemetry disabled: {err}");
            }
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = telemetry_config;

    runtime.source_hash = source_hash;
    runtime.state_path = state_path;
    runtime.resume_state = resume_state;
    runtime.interrupt_after = interrupt_after;
    runtime.abort_after = abort_after;
    runtime.telemetry_root = SpanContext::root();
    runtime.emit_event("run_start", serde_json::json!({"flow": "main"}));
    let telemetry_start = monotonic_ms();
    runtime.emit_telemetry(
        runtime.telemetry_root.clone(),
        EventKind::SessionStart,
        serde_json::json!({"flow": "main"}),
    );
    let result = match runtime.init_inputs(inputs) {
        Ok(()) => runtime.run_main(),
        Err(failure) => Err(failure),
    };
    if let Err(failure) = &result {
        runtime.emit_event(
            "failure",
            serde_json::json!({
                "kind": failure.kind,
                "unit": failure.unit,
                "step": failure.step,
                "reason": failure.reason,
            }),
        );
    }
    let duration_ms = elapsed_ms(telemetry_start);
    let ok = result.is_ok();
    runtime.emit_telemetry(
        runtime.telemetry_root.clone(),
        EventKind::SessionEnd,
        serde_json::json!({
            "duration_ms": duration_ms,
            "exit_code": if ok { 0 } else { 1 },
            "ok": ok,
        }),
    );
    if let Err(failure) = &result {
        runtime.emit_telemetry(
            runtime.telemetry_root.clone(),
            EventKind::Error,
            serde_json::json!({
                "kind": failure.kind,
                "unit": failure.unit,
                "step": failure.step,
                "reason": failure.reason,
            }),
        );
    }
    runtime.emit_event("run_end", serde_json::json!({"ok": ok}));
    if let Some(path) = &events_path {
        let lines: String = runtime
            .events
            .iter()
            .map(|event| format!("{event}\n"))
            .collect();
        let _ = fs::write(path, lines);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(mut rt) = telemetry_runtime {
        rt.shutdown();
    }
    let stdout = runtime.stdout;
    let events = runtime.events;
    let interrupted = runtime.interrupted;
    let aborted = runtime.aborted;
    RunReport {
        stdout,
        events,
        failure: result.err(),
        interrupted,
        aborted,
    }
}

struct Runtime {
    file: File,
    base: Option<PathBuf>,
    units: HashMap<String, UnitDecl>,
    agents: HashMap<String, AgentDecl>,
    llms: HashMap<String, LlmDecl>,
    dotenv: crate::llm::DotEnv,
    rt_types: HashMap<String, Type>,
    inputs: HashMap<String, Value>,
    stdout: Vec<String>,
    events: Vec<serde_json::Value>,
    step_counter: usize,
    source_hash: String,
    state_path: Option<PathBuf>,
    resume_state: Option<SavedState>,
    interrupt_after: Option<usize>,
    abort_after: Option<usize>,
    interrupted: bool,
    aborted: bool,
    telemetry: Arc<dyn TelemetryEmitter>,
    telemetry_root: SpanContext,
    control_state: Option<Arc<AtomicU8>>,
}

impl Runtime {
    fn new(file: File, base: Option<PathBuf>) -> Self {
        let mut units = HashMap::new();
        for unit in &file.units {
            units.insert(unit.name.clone(), unit.clone());
        }
        let mut agents = HashMap::new();
        for agent in &file.agents {
            agents.insert(agent.name.clone(), agent.clone());
        }
        let mut llms = HashMap::new();
        for llm in &file.llms {
            llms.insert(llm.name.clone(), llm.clone());
        }
        let dotenv = crate::llm::DotEnv::load(base.as_deref());
        let mut rt_types = HashMap::new();
        for decl in &file.types {
            match decl {
                TypeDecl::Alias { name, ty, .. } => {
                    rt_types.insert(name.clone(), ty.clone());
                }
                TypeDecl::Like { .. } => {}
            }
        }
        for interface in &file.interfaces {
            rt_types.insert(
                interface.name.clone(),
                Type::Object(interface.fields.clone()),
            );
        }
        Self {
            file,
            base,
            units,
            agents,
            llms,
            dotenv,
            rt_types,
            inputs: HashMap::new(),
            stdout: Vec::new(),
            events: Vec::new(),
            step_counter: 0,
            source_hash: String::new(),
            state_path: None,
            resume_state: None,
            interrupt_after: None,
            abort_after: None,
            interrupted: false,
            aborted: false,
            telemetry: Arc::new(NoopEmitter),
            telemetry_root: SpanContext::root(),
            control_state: None,
        }
    }

    fn emit_telemetry(&self, ctx: SpanContext, kind: EventKind, payload: serde_json::Value) {
        self.telemetry.emit(TelemetryEvent::new(ctx, kind, payload));
    }

    fn child_span(&self) -> SpanContext {
        self.telemetry_root.child()
    }

    fn emit_event(&mut self, event: &str, fields: serde_json::Value) {
        let seq = self.events.len() + 1;
        let mut map = serde_json::Map::new();
        map.insert("seq".to_string(), serde_json::json!(seq));
        map.insert("event".to_string(), serde_json::json!(event));
        if let serde_json::Value::Object(fields) = fields {
            for (key, value) in fields {
                map.insert(key, value);
            }
        }
        self.events.push(serde_json::Value::Object(map));
    }

    fn init_inputs(
        &mut self,
        provided: Option<&serde_json::Map<String, JsonValue>>,
    ) -> Result<(), Failure> {
        let inputs = self.file.inputs.clone();
        for input in inputs {
            let value = if let Some(json_value) =
                provided.and_then(|map| map.get(&input.name))
            {
                let expected = self.resolve_rt_type(&input.ty);
                json_to_value(json_value, Some(&expected))
            } else if let Some(default) = &input.default {
                let env = self.env_from_inputs();
                self.eval_expr(default, &env, "main")?
            } else {
                Value::Nothing
            };
            if let Err(reason) = self.validate_against_ast(&value, &input.ty, &input.name) {
                return Err(Failure::invalid("main", input.name.clone(), reason));
            }
            self.inputs.insert(input.name, value);
        }
        Ok(())
    }

    fn env_from_inputs(&self) -> ValEnv {
        let mut env = ValEnv::root();
        for (name, value) in &self.inputs {
            env.bind(name.clone(), value.clone());
        }
        env
    }

    fn run_main(&mut self) -> Result<(), Failure> {
        if let Some(unit) = self.units.get("main").cloned() {
            if unit.kind == UnitKind::Flow {
                self.call_unit_inner("main", Vec::new()).map(|_| ())
            } else {
                Err(Failure::failed(
                    "main",
                    "main",
                    "the main unit must be a flow",
                ))
            }
        } else {
            let stmts = self.file.main_stmts.clone();
            let mut env = self.env_from_inputs();
            let _ = self.exec_stmts(&stmts, &mut env, "main")?;
            Ok(())
        }
    }

    fn call_unit(&mut self, name: &str, args: Vec<ArgVal>) -> Result<Value, Failure> {
        let kind = self
            .units
            .get(name)
            .map(|unit| match unit.kind {
                UnitKind::Code => "code",
                UnitKind::Task => "task",
                UnitKind::Flow => "flow",
            })
            .unwrap_or("unknown");
        let inputs = args
            .iter()
            .map(|arg| {
                serde_json::json!({
                    "name": arg.name,
                    "value": value_to_json(&arg.value),
                })
            })
            .collect::<Vec<_>>();
        self.emit_event(
            "call_start",
            serde_json::json!({"unit": name, "kind": kind, "inputs": inputs}),
        );
        let result = self.call_unit_inner(name, args);
        match &result {
            Ok(value) => self.emit_event(
                "call_end",
                serde_json::json!({"unit": name, "ok": true, "result": value_to_json(value)}),
            ),
            Err(failure) => self.emit_event(
                "call_end",
                serde_json::json!({"unit": name, "ok": false, "kind": failure.kind}),
            ),
        }
        result
    }

    fn call_unit_inner(&mut self, name: &str, args: Vec<ArgVal>) -> Result<Value, Failure> {
        let Some(unit) = self.units.get(name).cloned() else {
            return Err(Failure::failed(
                name,
                "call",
                format!("unknown unit `{name}`"),
            ));
        };
        let mut env = ValEnv::root();
        if unit.kind == UnitKind::Flow && name == "main" {
            for (input_name, input_value) in &self.inputs {
                env.bind(input_name.clone(), input_value.clone());
            }
        }
        bind_params(&unit, &args, &mut env);
        for (index, param) in unit.params.iter().enumerate() {
            let value = arg_for_param(&args, index, &param.name);
            if let Err(reason) = self.validate_against_ast(&value, &param.ty, &param.name) {
                return Err(Failure::invalid(&unit.name, param.name.clone(), reason));
            }
        }
        let eval_env = env.clone();
        let result = match unit.kind {
            UnitKind::Code => self.call_code(&unit, &args, env)?,
            UnitKind::Task => self.call_task(&unit, &args, env)?,
            UnitKind::Flow => {
                let value = self.call_flow(&unit, env)?;
                if !self.aborted && !self.interrupted {
                    self.eval_unit_checks(&unit, &eval_env, &value)?;
                }
                value
            }
        };
        if self.interrupted || self.aborted {
            return Ok(Value::Nothing);
        }
        if let Some(ast_ty) = &unit.result {
            if let Err(reason) =
                self.validate_against_ast(&result, ast_ty, &format!("{} result", unit.name))
            {
                return Err(Failure::invalid(&unit.name, &unit.name, reason));
            }
        }
        Ok(result)
    }

    fn call_code(
        &mut self,
        unit: &UnitDecl,
        args: &[ArgVal],
        base_env: ValEnv,
    ) -> Result<Value, Failure> {
        let attempts = 1 + unit.retry.as_ref().map(|r| r.count).unwrap_or(0);
        let mut last_failure = None;
        for attempt in 1..=attempts {
            let outcome = match self.exec_code_body(unit, &base_env) {
                Ok(value) => match self.eval_unit_checks(unit, &base_env, &value) {
                    Ok(()) => Ok(value),
                    Err(failure) => Err(failure),
                },
                Err(failure) => Err(failure),
            };
            match outcome {
                Ok(value) => return Ok(value),
                Err(failure) => {
                    last_failure = Some(failure.clone());
                    if attempt < attempts {
                        self.emit_event(
                            "retry",
                            serde_json::json!({"unit": unit.name, "attempt": attempt}),
                        );
                    }
                }
            }
        }
        if let Some(fallback) = &unit.fallback {
            self.emit_event(
                "fallback",
                serde_json::json!({"unit": unit.name, "fallback": fallback}),
            );
            return self.call_unit(fallback, args.to_vec());
        }
        Err(last_failure.unwrap_or_else(|| {
            Failure::failed(&unit.name, &unit.name, format!("code `{}` failed", unit.name))
        }))
    }

    fn exec_code_body(&mut self, unit: &UnitDecl, env: &ValEnv) -> Result<Value, Failure> {
        let Some(run) = &unit.run else {
            return Err(Failure::failed(
                &unit.name,
                &unit.name,
                format!("code `{}` has no `run` clause", unit.name),
            ));
        };
        let command = self.render_template(run, env, &unit.name, true)?;
        let timeout = within_duration(unit);
        let ctx = self.child_span();
        let capture = self.telemetry.capture_payload();
        self.emit_telemetry(
            ctx.clone(),
            EventKind::CommandExec,
            serde_json::json!({"cmd": command, "phase": "start"}),
        );
        let started = monotonic_ms();
        let shell_result = run_shell_timed(&command, timeout);
        let duration_ms = elapsed_ms(started);
        let (stdout, stderr, success, timed_out) = match shell_result {
            Ok(values) => values,
            Err(reason) => {
                let mut payload = serde_json::json!({
                    "cmd": command,
                    "duration_ms": duration_ms,
                    "exit_code": -1,
                    "error": reason,
                });
                if capture {
                    if let Some(obj) = payload.as_object_mut() {
                        obj.insert("stdout".to_string(), serde_json::Value::String(String::new()));
                        obj.insert("stderr".to_string(), serde_json::Value::String(String::new()));
                    }
                }
                self.emit_telemetry(ctx, EventKind::CommandExec, payload);
                return Err(Failure::failed(
                    &unit.name,
                    format!("{}:run", unit.name),
                    reason,
                ));
            }
        };
        let mut end_payload = serde_json::json!({
            "cmd": command,
            "duration_ms": duration_ms,
            "exit_code": if success { 0 } else { 1 },
            "stdout_len": stdout.len(),
            "stderr_len": stderr.len(),
            "timed_out": timed_out,
        });
        if capture {
            if let Some(obj) = end_payload.as_object_mut() {
                obj.insert("stdout".to_string(), serde_json::Value::String(stdout.clone()));
                obj.insert("stderr".to_string(), serde_json::Value::String(stderr.clone()));
            }
        }
        self.emit_telemetry(ctx.clone(), EventKind::CommandExec, end_payload);
        if timed_out {
            let failure = Failure::timeout(
                &unit.name,
                format!("{}:run", unit.name),
                "command timed out",
            );
            self.emit_telemetry(
                ctx,
                EventKind::Error,
                serde_json::json!({"unit": unit.name, "kind": failure.kind, "reason": failure.reason}),
            );
            return Err(failure);
        }
        if !success {
            let reason = if !stderr.trim().is_empty() {
                tail_text(stderr.trim(), 400)
            } else {
                "command exited non-zero".to_string()
            };
            let failure = Failure::failed(
                &unit.name,
                format!("{}:run", unit.name),
                reason,
            );
            self.emit_telemetry(
                ctx,
                EventKind::Error,
                serde_json::json!({"unit": unit.name, "kind": failure.kind, "reason": failure.reason}),
            );
            return Err(failure);
        }
        if let Some(OutputMode::File(path)) = &unit.output {
            return Ok(Value::File(path.clone()));
        }
        self.parse_output(unit.result.as_ref(), &stdout, &unit.name)
    }

    fn call_task(
        &mut self,
        unit: &UnitDecl,
        args: &[ArgVal],
        base_env: ValEnv,
    ) -> Result<Value, Failure> {
        let attempts = 1 + unit.retry.as_ref().map(|r| r.count).unwrap_or(0);
        let mut last_failure = None;
        let mut feedback: Option<String> = None;
        for attempt in 1..=attempts {
            let outcome = match self.exec_task_body(unit, &base_env, feedback.as_deref()) {
                Ok(value) => match self.eval_unit_checks(unit, &base_env, &value) {
                    Ok(()) => Ok(value),
                    Err(failure) => Err(failure),
                },
                Err(failure) => Err(failure),
            };
            match outcome {
                Ok(value) => return Ok(value),
                Err(failure) => {
                    feedback = Some(failure.reason.clone());
                    last_failure = Some(failure.clone());
                    if attempt < attempts {
                        self.emit_event(
                            "retry",
                            serde_json::json!({"unit": unit.name, "attempt": attempt}),
                        );
                    }
                }
            }
        }
        if let Some(fallback) = &unit.fallback {
            self.emit_event(
                "fallback",
                serde_json::json!({"unit": unit.name, "fallback": fallback}),
            );
            return self.call_unit(fallback, args.to_vec());
        }
        Err(last_failure.unwrap_or_else(|| {
            Failure::failed(&unit.name, &unit.name, format!("task `{}` failed", unit.name))
        }))
    }

    fn exec_task_body(
        &mut self,
        unit: &UnitDecl,
        env: &ValEnv,
        feedback: Option<&str>,
    ) -> Result<Value, Failure> {
        let agent_name = unit.with.clone().unwrap_or_else(|| "echo".to_string());
        let mut prompt = match &unit.instruct {
            Some(Instruct::Text(template)) => {
                self.render_template(template, env, &unit.name, false)?
            }
            Some(Instruct::File(path)) => {
                let (_, rendered) =
                    self.render_prompt_file(path, env, &unit.name, &unit.name, false)?;
                rendered
            }
            None => String::new(),
        };

        if let Some(feedback_text) = feedback {
            prompt.push_str("\n\nRetry feedback:\n");
            let mut retry_env = env.clone();
            retry_env.bind(
                "feedback".to_string(),
                Value::Text(feedback_text.to_string()),
            );
            let feedback_file = unit
                .retry
                .as_ref()
                .and_then(|retry| retry.feedback_file.clone());
            if let Some(path) = feedback_file {
                match self.render_prompt_file(
                    &path,
                    &retry_env,
                    &unit.name,
                    &unit.name,
                    false,
                ) {
                    Ok((template, content)) => {
                        if template_uses_name(&template, "feedback") {
                            prompt.push_str(&content);
                        } else {
                            prompt.push_str(&content);
                            prompt.push_str("\n\n");
                            prompt.push_str(feedback_text);
                        }
                    }
                    Err(failure) => {
                        prompt.push_str(&format!(
                            "(failed to render retry instructions: {})\n",
                            failure.reason
                        ));
                        prompt.push_str(feedback_text);
                    }
                }
            } else {
                prompt.push_str(feedback_text);
            }
        }

        let model = self.resolve_task_model(unit, &agent_name);
        let think = self.resolve_task_think(unit, &agent_name);
        let capture = self.telemetry.capture_payload();
        let ctx = self.child_span();
        let mut call_payload = serde_json::json!({
            "agent": agent_name,
            "model": model,
            "think": think,
            "request_len": prompt.len(),
        });
        if capture {
            if let Some(obj) = call_payload.as_object_mut() {
                obj.insert("request".to_string(), serde_json::Value::String(prompt.clone()));
            }
        }
        self.emit_telemetry(ctx.clone(), EventKind::AgentCall, call_payload);
        let started = monotonic_ms();
        let result = self.exec_task_prompt(unit, &agent_name, &prompt);
        let duration_ms = elapsed_ms(started);
        match &result {
            Ok(value) => {
                let rendered = render_value(value);
                let mut response_payload = serde_json::json!({
                    "agent": agent_name,
                    "model": model,
                    "think": think,
                    "duration_ms": duration_ms,
                    "ok": true,
                    "result_len": rendered.len(),
                });
                if capture {
                    if let Some(obj) = response_payload.as_object_mut() {
                        obj.insert("result".to_string(), serde_json::Value::String(rendered));
                    }
                }
                self.emit_telemetry(ctx, EventKind::AgentResponse, response_payload);
            }
            Err(failure) => {
                self.emit_telemetry(
                    ctx.clone(),
                    EventKind::AgentResponse,
                    serde_json::json!({
                        "agent": agent_name,
                        "model": model,
                        "think": think,
                        "duration_ms": duration_ms,
                        "ok": false,
                    }),
                );
                self.emit_telemetry(
                    ctx,
                    EventKind::Error,
                    serde_json::json!({
                        "unit": unit.name,
                        "agent": agent_name,
                        "kind": failure.kind,
                        "reason": failure.reason,
                    }),
                );
            }
        }
        result
    }

    fn resolve_task_model(&self, unit: &UnitDecl, agent_name: &str) -> String {
        if let Some(model) = &unit.model {
            return model.clone();
        }
        self.agents
            .get(agent_name)
            .and_then(|agent| {
                agent.clauses.iter().find_map(|clause| match clause {
                    AgentClause::Model(value) => Some(value.clone()),
                    _ => None,
                })
            })
            .unwrap_or_default()
    }

    fn resolve_task_think(&self, unit: &UnitDecl, agent_name: &str) -> String {
        if let Some(think) = &unit.think {
            return think.clone();
        }
        self.agents
            .get(agent_name)
            .and_then(|agent| {
                agent.clauses.iter().find_map(|clause| match clause {
                    AgentClause::Think(value) => Some(value.clone()),
                    _ => None,
                })
            })
            .unwrap_or_default()
    }

    fn exec_task_prompt(
        &mut self,
        unit: &UnitDecl,
        agent_name: &str,
        prompt: &str,
    ) -> Result<Value, Failure> {
        if agent_name == "echo" {
            return Ok(match &unit.result {
                None | Some(Type::Nothing) => Value::Nothing,
                Some(Type::Text) => Value::Text(prompt.to_string()),
                Some(ty) => {
                    let resolved = self.resolve_rt_type(ty);
                    if let Ok(json) = serde_json::from_str::<JsonValue>(prompt.trim()) {
                        json_to_value(&json, Some(&resolved))
                    } else {
                        Value::Text(prompt.to_string())
                    }
                }
            });
        }

        let Some(agent) = self.agents.get(agent_name).cloned() else {
            return Err(Failure::failed(
                &unit.name,
                &unit.name,
                format!("unknown agent `{agent_name}`"),
            ));
        };
        let cli = agent
            .clauses
            .iter()
            .find_map(|clause| match clause {
                AgentClause::Cli(value) => Some(value.clone()),
                _ => None,
            })
            .ok_or_else(|| {
                Failure::failed(
                    &unit.name,
                    &unit.name,
                    format!("agent `{agent_name}` has no cli"),
                )
            })?;
        let mut command = Command::new(cli);
        for clause in &agent.clauses {
            if let AgentClause::Args(values) = clause {
                command.args(values);
            }
        }
        command.arg(prompt);
        let output = command.output().map_err(|err| {
            Failure::failed(
                &unit.name,
                &unit.name,
                format!("failed to launch agent `{agent_name}`: {err}"),
            )
        })?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(Failure::failed(
                &unit.name,
                &unit.name,
                if stderr.trim().is_empty() {
                    "agent exited non-zero".to_string()
                } else {
                    tail_text(stderr.trim(), 400)
                },
            ));
        }
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        self.parse_output(unit.result.as_ref(), &stdout, &unit.name)
    }

    fn call_flow(&mut self, unit: &UnitDecl, mut env: ValEnv) -> Result<Value, Failure> {
        let stmts = unit.statements.clone();
        let checkpointing = unit.name == "main"
            && (self.state_path.is_some()
                || self.resume_state.is_some()
                || self.interrupt_after.is_some()
                || self.abort_after.is_some());

        let signal_result = if checkpointing {
            let mut start_index = 0usize;
            if let Some(state) = self.resume_state.take() {
                start_index = state.completed_step.min(stmts.len());
                for (name, value) in state.bindings {
                    env.bind(name, value);
                }
            }
            self.save_checkpoint(start_index, &env);
            let mut result = Ok(Signal::Normal);
            for (idx, stmt) in stmts.iter().enumerate() {
                if idx < start_index {
                    continue;
                }
                if let Some(limit) = self.interrupt_after {
                    if idx >= limit {
                        self.interrupted = true;
                        break;
                    }
                }
                if let Some(limit) = self.abort_after {
                    if idx >= limit {
                        self.aborted = true;
                        break;
                    }
                }
                match self.exec_stmt(stmt, &mut env, &unit.name) {
                    Ok(Signal::Normal) => {
                        self.save_checkpoint(idx + 1, &env);
                    }
                    Ok(signal) => {
                        self.save_checkpoint(idx + 1, &env);
                        result = Ok(signal);
                        break;
                    }
                    Err(failure) => {
                        result = Err(failure);
                        break;
                    }
                }
            }
            result
        } else {
            self.exec_stmts(&stmts, &mut env, &unit.name)
        };

        match signal_result {
            Ok(Signal::Return(value)) => Ok(value.unwrap_or(Value::Nothing)),
            Ok(Signal::Recover(value)) => Ok(value),
            Ok(_) => Ok(Value::Nothing),
            Err(failure) => {
                if let Some(handler) = unit.handler.clone() {
                    match self.exec_handler(&handler, failure.clone(), &env, &unit.name)? {
                        HandlerOutcome::Return(value) => {
                            Ok(value.unwrap_or(Value::Nothing))
                        }
                        HandlerOutcome::Recover(value) => Ok(value),
                        HandlerOutcome::Propagate => Err(failure),
                        HandlerOutcome::Next
                        | HandlerOutcome::Done
                        | HandlerOutcome::Aborted => Err(failure),
                    }
                } else {
                    Err(failure)
                }
            }
        }
    }

    fn save_checkpoint(&self, completed_step: usize, env: &ValEnv) {
        let Some(path) = &self.state_path else {
            return;
        };
        let mut bindings = HashMap::new();
        for scope in &env.scopes {
            for (name, value) in scope {
                bindings.insert(name.clone(), value.clone());
            }
        }
        let state = SavedState {
            source_hash: self.source_hash.clone(),
            completed_step,
            bindings,
        };
        if let Ok(raw) = serde_json::to_string(&state) {
            let _ = fs::write(path, raw);
        }
    }

    fn poll_control(&mut self) -> Result<Option<Signal>, Failure> {
        if let Some(state) = &self.control_state {
            loop {
                match state.load(Ordering::Relaxed) {
                    STATE_ABORT => {
                        self.aborted = true;
                        return Ok(Some(Signal::Aborted));
                    }
                    STATE_PAUSED => {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    _ => return Ok(None),
                }
            }
        }
        Ok(None)
    }

    fn exec_stmts(
        &mut self,
        stmts: &[Stmt],
        env: &mut ValEnv,
        unit_name: &str,
    ) -> Result<Signal, Failure> {
        for stmt in stmts {
            if let Some(signal) = self.poll_control()? {
                return Ok(signal);
            }
            let signal = self.exec_stmt(stmt, env, unit_name)?;
            if !matches!(signal, Signal::Normal) {
                return Ok(signal);
            }
        }
        Ok(Signal::Normal)
    }

    fn exec_stmt(
        &mut self,
        stmt: &Stmt,
        env: &mut ValEnv,
        unit_name: &str,
    ) -> Result<Signal, Failure> {
        self.step_counter += 1;
        let step = format!("{}:{}:{}", unit_name, stmt.line, self.step_counter);
        self.emit_event(
            "step_start",
            serde_json::json!({"step": step, "unit": unit_name, "line": stmt.line}),
        );
        let result = self.exec_stmt_inner(stmt, env, unit_name);
        self.emit_event(
            "step_end",
            serde_json::json!({"step": step, "unit": unit_name}),
        );
        result
    }

    fn exec_stmt_inner(
        &mut self,
        stmt: &Stmt,
        env: &mut ValEnv,
        unit_name: &str,
    ) -> Result<Signal, Failure> {
        match &stmt.kind {
            StmtKind::Bind {
                name,
                expr,
                handler,
            } => {
                let value = match self.eval_expr(expr, env, unit_name) {
                    Ok(value) => value,
                    Err(failure) => {
                        if let Some(handler) = handler {
                            match self.exec_handler(handler, failure.clone(), env, unit_name)? {
                                HandlerOutcome::Recover(value) => value,
                                HandlerOutcome::Return(value) => {
                                    return Ok(Signal::Return(value))
                                }
                                HandlerOutcome::Next => return Ok(Signal::Next),
                                HandlerOutcome::Done => return Ok(Signal::Done),
                                HandlerOutcome::Aborted => return Ok(Signal::Aborted),
                                HandlerOutcome::Propagate => return Err(failure),
                            }
                        } else {
                            return Err(failure);
                        }
                    }
                };
                env.bind(name.clone(), value);
                Ok(Signal::Normal)
            }
            StmtKind::Return(value) => match value {
                Some(expr) => {
                    let value = self.eval_expr(expr, env, unit_name)?;
                    Ok(Signal::Return(Some(value)))
                }
                None => Ok(Signal::Return(None)),
            },
            StmtKind::Print(template) => {
                let text = self.render_template(template, env, unit_name, false)?;
                self.emit_event("print", serde_json::json!({"text": text}));
                self.stdout.push(text);
                Ok(Signal::Normal)
            }
            StmtKind::Fail(template) => {
                let reason = self.render_template(template, env, unit_name, false)?;
                Err(Failure::failed(
                    unit_name,
                    format!("{}:{}", unit_name, stmt.line),
                    reason,
                ))
            }
            StmtKind::Done => Ok(Signal::Done),
            StmtKind::Next => Ok(Signal::Next),
            StmtKind::RecoverWith(expr) => {
                let value = self.eval_expr(expr, env, unit_name)?;
                Ok(Signal::Recover(value))
            }
            StmtKind::If {
                cond,
                then_body,
                else_ifs,
                else_body,
            } => {
                if self.eval_cond(cond, env, unit_name)? {
                    return self.exec_body(then_body, env, unit_name);
                }
                for (else_cond, body) in else_ifs {
                    if self.eval_cond(else_cond, env, unit_name)? {
                        return self.exec_body(body, env, unit_name);
                    }
                }
                if let Some(body) = else_body {
                    return self.exec_body(body, env, unit_name);
                }
                Ok(Signal::Normal)
            }
            StmtKind::When {
                expr,
                arms,
                else_body,
            } => {
                let value = self.eval_expr(expr, env, unit_name)?;
                let word = value_to_word(&value);
                if let Some(word) = word {
                    for (arm_word, body) in arms {
                        if arm_word == &word {
                            return self.exec_body(body, env, unit_name);
                        }
                    }
                }
                if let Some(body) = else_body {
                    return self.exec_body(body, env, unit_name);
                }
                Ok(Signal::Normal)
            }
            StmtKind::ForEach {
                binding,
                var,
                list,
                body,
            } => {
                let list_value = self.eval_expr(list, env, unit_name)?;
                let items = match list_value {
                    Value::List(items) => items,
                    _ => Vec::new(),
                };
                let mut collected = Vec::new();
                for item in items {
                    let mut child = env.clone();
                    child.push();
                    child.bind(var.clone(), item);
                    if binding.is_some() && body.stmts.len() == 1 {
                        if let StmtKind::Expr { expr, handler } = &body.stmts[0].kind {
                            match self.eval_expr(expr, &child, unit_name) {
                                Ok(value) => collected.push(value),
                                Err(failure) => {
                                    if let Some(handler) = handler {
                                        match self.exec_handler(
                                            handler,
                                            failure.clone(),
                                            &child,
                                            unit_name,
                                        )? {
                                            HandlerOutcome::Recover(value) => {
                                                collected.push(value)
                                            }
                                            HandlerOutcome::Next => continue,
                                            HandlerOutcome::Done => break,
                                            HandlerOutcome::Aborted => {
                                                return Ok(Signal::Aborted)
                                            }
                                            HandlerOutcome::Return(value) => {
                                                return Ok(Signal::Return(value))
                                            }
                                            HandlerOutcome::Propagate => {
                                                return Err(failure)
                                            }
                                        }
                                    } else {
                                        return Err(failure);
                                    }
                                }
                            }
                            continue;
                        }
                    }
                    match self.exec_stmts(&body.stmts, &mut child, unit_name)? {
                        Signal::Normal => {}
                        Signal::Next => continue,
                        Signal::Done => break,
                        Signal::Return(value) => return Ok(Signal::Return(value)),
                        Signal::Recover(value) => return Ok(Signal::Recover(value)),
                        Signal::Aborted => return Ok(Signal::Aborted),
                    }
                }
                if let Some(binding) = binding {
                    env.bind(binding.clone(), Value::List(collected));
                }
                Ok(Signal::Normal)
            }
            StmtKind::UpTo {
                n,
                body,
                otherwise,
            } => {
                let mut did_done = false;
                for _ in 0..*n {
                    let mut child = env.clone();
                    child.push();
                    match self.exec_stmts(&body.stmts, &mut child, unit_name)? {
                        Signal::Normal => {}
                        Signal::Next => continue,
                        Signal::Done => {
                            did_done = true;
                            break;
                        }
                        Signal::Return(value) => return Ok(Signal::Return(value)),
                        Signal::Recover(value) => return Ok(Signal::Recover(value)),
                        Signal::Aborted => return Ok(Signal::Aborted),
                    }
                }
                if !did_done {
                    if let Some(otherwise) = otherwise {
                        return self.exec_body(otherwise, env, unit_name);
                    }
                }
                Ok(Signal::Normal)
            }
            StmtKind::Expr { expr, handler } => {
                match self.eval_expr(expr, env, unit_name) {
                    Ok(_) => Ok(Signal::Normal),
                    Err(failure) => {
                        if let Some(handler) = handler {
                            match self.exec_handler(handler, failure.clone(), env, unit_name)? {
                                HandlerOutcome::Recover(_) => Ok(Signal::Normal),
                                HandlerOutcome::Return(value) => Ok(Signal::Return(value)),
                                HandlerOutcome::Next => Ok(Signal::Next),
                                HandlerOutcome::Done => Ok(Signal::Done),
                                HandlerOutcome::Aborted => Ok(Signal::Aborted),
                                HandlerOutcome::Propagate => Err(failure),
                            }
                        } else {
                            Err(failure)
                        }
                    }
                }
            }
        }
    }

    fn exec_body(
        &mut self,
        body: &Body,
        env: &ValEnv,
        unit_name: &str,
    ) -> Result<Signal, Failure> {
        let mut child = env.clone();
        child.push();
        self.exec_stmts(&body.stmts, &mut child, unit_name)
    }

    fn exec_handler(
        &mut self,
        handler: &Handler,
        failure: Failure,
        env: &ValEnv,
        unit_name: &str,
    ) -> Result<HandlerOutcome, Failure> {
        let mut handler_env = env.clone();
        handler_env.push();
        if let Some(name) = &handler.name {
            let failure_value = Value::Record(vec![
                ("kind".to_string(), Value::Word(failure.kind.clone())),
                ("unit".to_string(), Value::Text(failure.unit.clone())),
                ("step".to_string(), Value::Text(failure.step.clone())),
                ("reason".to_string(), Value::Text(failure.reason.clone())),
            ]);
            handler_env.bind(name.clone(), failure_value);
        }
        self.emit_event(
            "handler",
            serde_json::json!({"name": handler.name, "reason": failure.reason}),
        );
        let signal = self.exec_stmts(&handler.body.stmts, &mut handler_env, unit_name)?;
        Ok(match signal {
            Signal::Recover(value) => HandlerOutcome::Recover(value),
            Signal::Return(value) => HandlerOutcome::Return(value),
            Signal::Next => HandlerOutcome::Next,
            Signal::Done => HandlerOutcome::Done,
            Signal::Aborted => HandlerOutcome::Aborted,
            Signal::Normal => HandlerOutcome::Propagate,
        })
    }

    fn eval_expr(
        &mut self,
        expr: &Expr,
        env: &ValEnv,
        unit_name: &str,
    ) -> Result<Value, Failure> {
        match &expr.kind {
            ExprKind::String(template) => {
                let text = self.render_template(template, env, unit_name, false)?;
                Ok(Value::Text(text))
            }
            ExprKind::Number(raw) => raw
                .parse::<f64>()
                .map(Value::Number)
                .map_err(|_| Failure::failed(unit_name, "expr", format!("invalid number `{raw}`"))),
            ExprKind::Bool(value) => Ok(Value::Bool(*value)),
            ExprKind::List(items) => {
                let mut out = Vec::new();
                for item in items {
                    out.push(self.eval_expr(item, env, unit_name)?);
                }
                Ok(Value::List(out))
            }
            ExprKind::Record(fields) => {
                let mut out = Vec::new();
                for (name, value) in fields {
                    out.push((name.clone(), self.eval_expr(value, env, unit_name)?));
                }
                Ok(Value::Record(out))
            }
            ExprKind::Name(name) => Ok(env
                .lookup(name)
                .unwrap_or_else(|| Value::Word(name.clone()))),
            ExprKind::Field(base, field) => {
                let base_value = self.eval_expr(base, env, unit_name)?;
                Ok(match base_value {
                    Value::Record(fields) => fields
                        .into_iter()
                        .find(|(name, _)| name == field)
                        .map(|(_, value)| value)
                        .unwrap_or(Value::Nothing),
                    _ => Value::Nothing,
                })
            }
            ExprKind::Call { name, args } => {
                let mut arg_values = Vec::new();
                for arg in args {
                    arg_values.push(ArgVal {
                        name: arg.name.clone(),
                        value: self.eval_expr(&arg.value, env, unit_name)?,
                    });
                }
                self.call_unit(name, arg_values)
            }
            ExprKind::InlineDo {
                prompt,
                with,
                model,
                think,
                result,
            } => {
                let prompt_text = match prompt {
                    Prompt::Text(template) => {
                        self.render_template(template, env, unit_name, false)?
                    }
                    Prompt::File(path) => {
                        let (_, rendered) =
                            self.render_prompt_file(path, env, unit_name, "do", false)?;
                        rendered
                    }
                };
                let agent_name = with.clone().unwrap_or_else(|| "echo".to_string());
                let model_name = model.clone().unwrap_or_else(|| {
                    self.agents
                        .get(&agent_name)
                        .and_then(|agent| {
                            agent.clauses.iter().find_map(|clause| match clause {
                                AgentClause::Model(value) => Some(value.clone()),
                                _ => None,
                            })
                        })
                        .unwrap_or_default()
                });
                let think_name = think.clone().unwrap_or_else(|| {
                    self.agents
                        .get(&agent_name)
                        .and_then(|agent| {
                            agent.clauses.iter().find_map(|clause| match clause {
                                AgentClause::Think(value) => Some(value.clone()),
                                _ => None,
                            })
                        })
                        .unwrap_or_default()
                });
                let capture = self.telemetry.capture_payload();
                let ctx = self.child_span();
                let mut call_payload = serde_json::json!({
                    "agent": agent_name,
                    "model": model_name,
                    "think": think_name,
                    "request_len": prompt_text.len(),
                });
                if capture {
                    if let Some(obj) = call_payload.as_object_mut() {
                        obj.insert(
                            "request".to_string(),
                            serde_json::Value::String(prompt_text.clone()),
                        );
                    }
                }
                self.emit_telemetry(ctx.clone(), EventKind::AgentCall, call_payload);
                let started = monotonic_ms();
                let outcome: Result<Value, Failure> = if agent_name == "echo" {
                    Ok(match result {
                        None | Some(Type::Nothing) => Value::Nothing,
                        Some(Type::Text) => Value::Text(prompt_text),
                        Some(ty) => {
                            let resolved = self.resolve_rt_type(ty);
                            if let Ok(json) = serde_json::from_str::<JsonValue>(prompt_text.trim()) {
                                json_to_value(&json, Some(&resolved))
                            } else {
                                Value::Text(prompt_text)
                            }
                        }
                    })
                } else {
                    Err(Failure::failed(
                        unit_name,
                        "do",
                        format!("agent `{agent_name}` execution is not implemented"),
                    ))
                };
                let duration_ms = elapsed_ms(started);
                match &outcome {
                    Ok(value) => {
                        let rendered = render_value(value);
                        let mut response_payload = serde_json::json!({
                            "agent": agent_name,
                            "model": model_name,
                            "think": think_name,
                            "duration_ms": duration_ms,
                            "ok": true,
                            "result_len": rendered.len(),
                        });
                        if capture {
                            if let Some(obj) = response_payload.as_object_mut() {
                                obj.insert("result".to_string(), serde_json::Value::String(rendered));
                            }
                        }
                        self.emit_telemetry(ctx, EventKind::AgentResponse, response_payload);
                    }
                    Err(failure) => {
                        self.emit_telemetry(
                            ctx.clone(),
                            EventKind::AgentResponse,
                            serde_json::json!({
                                "agent": agent_name,
                                "model": model_name,
                                "think": think_name,
                                "duration_ms": duration_ms,
                                "ok": false,
                            }),
                        );
                        self.emit_telemetry(
                            ctx,
                            EventKind::Error,
                            serde_json::json!({
                                "unit": unit_name,
                                "agent": agent_name,
                                "kind": failure.kind,
                                "reason": failure.reason,
                            }),
                        );
                    }
                }
                outcome
            }
            ExprKind::Ask {
                prompt,
                llm,
                model,
                think,
                result,
            } => self.eval_ask(prompt, llm, model.as_deref(), think.as_deref(), result, env, unit_name),
            ExprKind::InlineRun { command, result } => {
                let rendered = self.render_template(command, env, unit_name, true)?;
                let capture = self.telemetry.capture_payload();
                let ctx = self.child_span();
                self.emit_telemetry(
                    ctx.clone(),
                    EventKind::CommandExec,
                    serde_json::json!({"cmd": rendered, "phase": "start"}),
                );
                let started = monotonic_ms();
                let shell_result = run_shell_timed(&rendered, None);
                let duration_ms = elapsed_ms(started);
                let (stdout, stderr, success, timed_out) = match shell_result {
                    Ok(values) => values,
                    Err(reason) => {
                        self.emit_telemetry(
                            ctx.clone(),
                            EventKind::CommandExec,
                            serde_json::json!({
                                "cmd": rendered,
                                "duration_ms": duration_ms,
                                "exit_code": -1,
                                "error": reason,
                            }),
                        );
                        self.emit_telemetry(
                            ctx,
                            EventKind::Error,
                            serde_json::json!({
                                "unit": unit_name,
                                "kind": "failed",
                                "reason": reason,
                            }),
                        );
                        return Err(Failure::failed(unit_name, "run", reason));
                    }
                };
                let mut end_payload = serde_json::json!({
                    "cmd": rendered,
                    "duration_ms": duration_ms,
                    "exit_code": if success { 0 } else { 1 },
                    "stdout_len": stdout.len(),
                    "stderr_len": stderr.len(),
                    "timed_out": timed_out,
                });
                if capture {
                    if let Some(obj) = end_payload.as_object_mut() {
                        obj.insert("stdout".to_string(), serde_json::Value::String(stdout.clone()));
                        obj.insert("stderr".to_string(), serde_json::Value::String(stderr.clone()));
                    }
                }
                self.emit_telemetry(ctx.clone(), EventKind::CommandExec, end_payload);
                if timed_out {
                    let failure = Failure::timeout(unit_name, "run", "timed out");
                    self.emit_telemetry(
                        ctx,
                        EventKind::Error,
                        serde_json::json!({
                            "unit": unit_name,
                            "kind": failure.kind,
                            "reason": failure.reason,
                        }),
                    );
                    return Err(failure);
                }
                if !success {
                    let reason = if stderr.trim().is_empty() {
                        "command exited non-zero".to_string()
                    } else {
                        tail_text(stderr.trim(), 400)
                    };
                    let failure = Failure::failed(unit_name, "run", reason);
                    self.emit_telemetry(
                        ctx,
                        EventKind::Error,
                        serde_json::json!({
                            "unit": unit_name,
                            "kind": failure.kind,
                            "reason": failure.reason,
                        }),
                    );
                    return Err(failure);
                }
                self.parse_output(result.as_ref(), &stdout, unit_name)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_ask(
        &mut self,
        prompt: &Prompt,
        llm: &Option<String>,
        model_override: Option<&str>,
        think_override: Option<&str>,
        result: &Option<Type>,
        env: &ValEnv,
        unit_name: &str,
    ) -> Result<Value, Failure> {
        let prompt_text = match prompt {
            Prompt::Text(template) => {
                self.render_template(template, env, unit_name, false)?
            }
            Prompt::File(path) => {
                let (_, rendered) =
                    self.render_prompt_file(path, env, unit_name, "ask", false)?;
                rendered
            }
        };
        let Some(llm_name) = llm.clone() else {
            return Err(Failure::failed(
                unit_name,
                "ask",
                "`ask` requires `with <llm>`",
            ));
        };
        let Some(decl) = self.llms.get(&llm_name).cloned() else {
            return Err(Failure::failed(
                unit_name,
                "ask",
                format!("unknown llm `{llm_name}`"),
            ));
        };
        let config = match crate::llm::resolve_llm(
            &decl,
            model_override,
            think_override,
            &self.dotenv,
        ) {
            Ok(config) => config,
            Err(err) => {
                let failure = Failure {
                    kind: err.kind.to_string(),
                    unit: unit_name.to_string(),
                    step: "ask".to_string(),
                    reason: err.reason,
                };
                self.emit_telemetry(
                    self.child_span(),
                    EventKind::Error,
                    serde_json::json!({
                        "unit": unit_name,
                        "llm": llm_name,
                        "kind": failure.kind,
                        "reason": failure.reason,
                    }),
                );
                return Err(failure);
            }
        };
        let capture = self.telemetry.capture_payload();
        let ctx = self.child_span();
        let mut call_payload = serde_json::json!({
            "llm": llm_name,
            "provider": config.provider,
            "model": config.model,
            "think": config.think.clone().unwrap_or_default(),
            "request_len": prompt_text.len(),
        });
        if capture {
            if let Some(obj) = call_payload.as_object_mut() {
                obj.insert(
                    "request".to_string(),
                    serde_json::Value::String(prompt_text.clone()),
                );
            }
        }
        self.emit_telemetry(ctx.clone(), EventKind::AgentCall, call_payload);
        let started = monotonic_ms();
        let completion = crate::llm::complete(&config, &prompt_text);
        let outcome: Result<Value, Failure> = match completion {
            Ok(text) => {
                if result.is_none() {
                    Ok(Value::Text(text))
                } else {
                    self.parse_output(result.as_ref(), &text, unit_name)
                }
            }
            Err(err) => Err(Failure {
                kind: err.kind.to_string(),
                unit: unit_name.to_string(),
                step: "ask".to_string(),
                reason: err.reason,
            }),
        };
        let duration_ms = elapsed_ms(started);
        match &outcome {
            Ok(value) => {
                let rendered = render_value(value);
                let mut response_payload = serde_json::json!({
                    "llm": llm_name,
                    "provider": config.provider,
                    "model": config.model,
                    "think": config.think.clone().unwrap_or_default(),
                    "duration_ms": duration_ms,
                    "ok": true,
                    "result_len": rendered.len(),
                });
                if capture {
                    if let Some(obj) = response_payload.as_object_mut() {
                        obj.insert("result".to_string(), serde_json::Value::String(rendered));
                    }
                }
                self.emit_telemetry(ctx, EventKind::AgentResponse, response_payload);
            }
            Err(failure) => {
                self.emit_telemetry(
                    ctx.clone(),
                    EventKind::AgentResponse,
                    serde_json::json!({
                        "llm": llm_name,
                        "provider": config.provider,
                        "model": config.model,
                        "think": config.think.clone().unwrap_or_default(),
                        "duration_ms": duration_ms,
                        "ok": false,
                    }),
                );
                self.emit_telemetry(
                    ctx,
                    EventKind::Error,
                    serde_json::json!({
                        "unit": unit_name,
                        "llm": llm_name,
                        "provider": config.provider,
                        "kind": failure.kind,
                        "reason": failure.reason,
                    }),
                );
            }
        }
        outcome
    }

    fn eval_cond(
        &mut self,
        cond: &Cond,
        env: &ValEnv,
        unit_name: &str,
    ) -> Result<bool, Failure> {
        match cond {
            Cond::Expr(expr) => Ok(matches!(
                self.eval_expr(expr, env, unit_name)?,
                Value::Bool(true)
            )),
            Cond::Not(inner) => Ok(!self.eval_cond(inner, env, unit_name)?),
            Cond::And(left, right) => {
                if !self.eval_cond(left, env, unit_name)? {
                    Ok(false)
                } else {
                    self.eval_cond(right, env, unit_name)
                }
            }
            Cond::Or(left, right) => {
                if self.eval_cond(left, env, unit_name)? {
                    Ok(true)
                } else {
                    self.eval_cond(right, env, unit_name)
                }
            }
            Cond::Compare {
                left, op, right, ..
            } => {
                let lv = self.eval_expr(left, env, unit_name)?;
                let rv = self.eval_expr(right, env, unit_name)?;
                Ok(match op {
                    CmpOp::Is => value_eq(&lv, &rv),
                    CmpOp::IsNot => !value_eq(&lv, &rv),
                    CmpOp::Lt | CmpOp::Le | CmpOp::Gt | CmpOp::Ge => {
                        let (Some(a), Some(b)) = (as_number(&lv), as_number(&rv)) else {
                            return Ok(false);
                        };
                        match op {
                            CmpOp::Lt => a < b,
                            CmpOp::Le => a <= b,
                            CmpOp::Gt => a > b,
                            CmpOp::Ge => a >= b,
                            _ => false,
                        }
                    }
                    CmpOp::In => match &rv {
                        Value::List(items) => items.iter().any(|item| value_eq(&lv, item)),
                        _ => false,
                    },
                })
            }
            Cond::IsEmpty { expr, negated, .. } => {
                let value = self.eval_expr(expr, env, unit_name)?;
                let empty = is_empty_value(&value);
                Ok(if *negated { !empty } else { empty })
            }
        }
    }

    fn render_prompt_file(
        &mut self,
        path: &str,
        env: &ValEnv,
        unit_name: &str,
        step: &str,
        shell_mode: bool,
    ) -> Result<(Template, String), Failure> {
        let full = match &self.base {
            Some(base) => base.join(path),
            None => PathBuf::from(path),
        };
        let raw = fs::read_to_string(&full).map_err(|err| {
            Failure::failed(
                unit_name,
                step,
                format!("failed to read prompt `{}`: {err}", full.display()),
            )
        })?;
        let template = crate::parser::parse_template_str(&raw, 1).map_err(|err| {
            Failure::invalid(
                unit_name,
                step,
                format!(
                    "invalid interpolation in prompt `{}`: {}",
                    full.display(),
                    err.message
                ),
            )
        })?;
        let rendered = self.render_template(&template, env, unit_name, shell_mode)?;
        Ok((template, rendered))
    }

    fn render_template(
        &mut self,
        template: &Template,
        env: &ValEnv,
        unit_name: &str,
        shell_mode: bool,
    ) -> Result<String, Failure> {
        let mut out = String::new();
        for part in &template.parts {
            match part {
                TemplatePart::Text(text) => out.push_str(text),
                TemplatePart::Expr(expr) => {
                    let value = self.eval_expr(expr, env, unit_name)?;
                    let rendered = render_value(&value);
                    if shell_mode {
                        out.push_str(&shell_quote(&rendered));
                    } else {
                        out.push_str(&rendered);
                    }
                }
            }
        }
        Ok(out)
    }

    fn resolve_rt_type(&self, ty: &Type) -> Type {
        match ty {
            Type::Named(name) => {
                if let Some(inner) = self.rt_types.get(name).cloned() {
                    self.resolve_rt_type(&inner)
                } else {
                    ty.clone()
                }
            }
            Type::List(inner) => Type::List(Box::new(self.resolve_rt_type(inner))),
            Type::Object(fields) => Type::Object(
                fields
                    .iter()
                    .map(|field| {
                        let mut cloned = field.clone();
                        cloned.ty = self.resolve_rt_type(&field.ty);
                        cloned
                    })
                    .collect(),
            ),
            Type::Union(members) => Type::Union(
                members
                    .iter()
                    .map(|member| self.resolve_rt_type(member))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    fn eval_unit_checks(
        &mut self,
        unit: &UnitDecl,
        base_env: &ValEnv,
        result: &Value,
    ) -> Result<(), Failure> {
        let contracts = unit.contracts.clone();
        let mut failures = Vec::new();
        for contract in contracts {
            if let ContractClause::Eval {
                result_name,
                conditions,
                ..
            } = contract
            {
                let mut eval_env = base_env.clone();
                eval_env.push();
                eval_env.bind(result_name, result.clone());
                for cond in &conditions {
                    let description = format_cond(cond);
                    match self.eval_cond(cond, &eval_env, &unit.name) {
                        Ok(true) => {}
                        Ok(false) => failures.push(description),
                        Err(failure) => {
                            failures.push(format!("{description} ({})", failure.reason))
                        }
                    }
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(Failure::invalid(
                &unit.name,
                format!("{}:eval", unit.name),
                format!("eval contract failed: {}", failures.join("; ")),
            ))
        }
    }

    fn validate_against_ast(
        &self,
        value: &Value,
        ast_ty: &Type,
        path: &str,
    ) -> Result<(), String> {
        let resolved = self.resolve_rt_type(ast_ty);
        self.validate_value(value, &resolved, path).map_err(|err| {
            if let Type::Named(name) = ast_ty {
                if !err.contains(name) {
                    return format!("{name}: {err}");
                }
            }
            err
        })
    }

    fn validate_value(&self, value: &Value, ty: &Type, path: &str) -> Result<(), String> {
        match ty {
            Type::Text => match value {
                Value::Text(_) => Ok(()),
                _ => Err(format!("{path}: expected text")),
            },
            Type::Number => match value {
                Value::Number(_) => Ok(()),
                _ => Err(format!("{path}: expected number")),
            },
            Type::Bool => match value {
                Value::Bool(_) => Ok(()),
                _ => Err(format!("{path}: expected bool")),
            },
            Type::File => match value {
                Value::File(path_value) | Value::Text(path_value) => {
                    if Path::new(path_value).is_file() {
                        Ok(())
                    } else {
                        Err(format!("{path}: file does not exist at `{path_value}`"))
                    }
                }
                _ => Err(format!("{path}: expected file")),
            },
            Type::Dir => match value {
                Value::Dir(path_value) | Value::Text(path_value) => {
                    if Path::new(path_value).is_dir() {
                        Ok(())
                    } else {
                        Err(format!("{path}: directory does not exist at `{path_value}`"))
                    }
                }
                _ => Err(format!("{path}: expected dir")),
            },
            Type::Nothing => match value {
                Value::Nothing => Ok(()),
                _ => Err(format!("{path}: expected nothing")),
            },
            Type::List(inner) => match value {
                Value::List(items) => {
                    for (index, item) in items.iter().enumerate() {
                        self.validate_value(item, inner, &format!("{path}[{index}]"))?;
                    }
                    Ok(())
                }
                _ => Err(format!("{path}: expected list")),
            },
            Type::Object(fields) => match value {
                Value::Record(record_fields) => {
                    for field in fields {
                        let found = record_fields
                            .iter()
                            .find(|(name, _)| name == &field.name);
                        match found {
                            Some((_, value)) => {
                                let field_path = format!("{path}.{}", field.name);
                                self.validate_value(value, &field.ty, &field_path)?;
                                if let Some(pattern) = &field.regex {
                                    let text = value_as_string(value).ok_or_else(|| {
                                        format!("{field_path}: validation regex requires text")
                                    })?;
                                    let regex = Regex::new(pattern).map_err(|err| {
                                        format!("{field_path}: invalid regex: {err}")
                                    })?;
                                    if !regex.is_match(&text) {
                                        return Err(format!(
                                            "{field_path}: value `{text}` does not match /{pattern}/"
                                        ));
                                    }
                                }
                            }
                            None if field.optional => {}
                            None => {
                                return Err(format!(
                                    "{path}.{}: required field is missing",
                                    field.name
                                ));
                            }
                        }
                    }
                    Ok(())
                }
                _ => Err(format!("{path}: expected record")),
            },
            Type::Word(word) => match value_as_string(value) {
                Some(text) if text == *word => Ok(()),
                _ => Err(format!("{path}: expected `{word}`")),
            },
            Type::Union(members) => {
                if members.iter().all(|m| matches!(m, Type::Word(_))) {
                    let words: Vec<String> = members
                        .iter()
                        .filter_map(|m| match m {
                            Type::Word(word) => Some(word.clone()),
                            _ => None,
                        })
                        .collect();
                    match value_as_string(value) {
                        Some(text) if words.iter().any(|w| w == &text) => Ok(()),
                        Some(text) => Err(format!(
                            "{path}: `{text}` is not a member of closed set {{{}}}",
                            words.join(", ")
                        )),
                        None => Err(format!("{path}: expected a set member")),
                    }
                } else {
                    for member in members {
                        if self.validate_value(value, member, path).is_ok() {
                            return Ok(());
                        }
                    }
                    Err(format!("{path}: value does not match any union member"))
                }
            }
            Type::Named(name) => {
                if let Some(inner) = self.rt_types.get(name).cloned() {
                    self.validate_value(value, &inner, path)
                } else {
                    Ok(())
                }
            }
        }
    }

    fn parse_output(
        &self,
        result: Option<&Type>,
        stdout: &str,
        unit_name: &str,
    ) -> Result<Value, Failure> {
        let resolved = result.map(|ty| self.resolve_rt_type(ty));
        match resolved {
            None | Some(Type::Nothing) => Ok(Value::Nothing),
            Some(Type::Text) => Ok(Value::Text(stdout.to_string())),
            Some(Type::File) => Ok(Value::File(stdout.trim().to_string())),
            Some(Type::Dir) => Ok(Value::Dir(stdout.trim().to_string())),
            Some(other) => {
                let json: JsonValue = serde_json::from_str(stdout.trim()).map_err(|err| {
                    Failure::invalid(
                        unit_name,
                        "parse",
                        format!("invalid JSON result: {err}"),
                    )
                })?;
                Ok(json_to_value(&json, Some(&other)))
            }
        }
    }
}

fn template_uses_name(template: &Template, name: &str) -> bool {
    template.parts.iter().any(|part| match part {
        TemplatePart::Text(_) => false,
        TemplatePart::Expr(expr) => matches!(&expr.kind, ExprKind::Name(found) if found == name),
    })
}

fn bind_params(unit: &UnitDecl, args: &[ArgVal], env: &mut ValEnv) {
    for (index, param) in unit.params.iter().enumerate() {
        let value = args
            .iter()
            .find(|arg| arg.name.as_deref() == Some(param.name.as_str()))
            .map(|arg| arg.value.clone())
            .or_else(|| args.get(index).map(|arg| arg.value.clone()))
            .unwrap_or(Value::Nothing);
        env.bind(param.name.clone(), value);
    }
}

fn run_shell_timed(
    command: &str,
    timeout: Option<Duration>,
) -> Result<(String, String, bool, bool), String> {
    let mut command_builder = Command::new("sh");
    command_builder.arg("-c").arg(command);
    run_command_timed(command_builder, timeout)
}

fn run_command_timed(
    mut command: Command,
    timeout: Option<Duration>,
) -> Result<(String, String, bool, bool), String> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|err| format!("failed to run command: {err}"))?;
    let mut stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| "failed to capture stdout".to_string())?;
    let mut stderr_pipe = child
        .stderr
        .take()
        .ok_or_else(|| "failed to capture stderr".to_string())?;
    let stdout_thread = std::thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buffer);
        buffer
    });
    let stderr_thread = std::thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut buffer);
        buffer
    });

    let start = monotonic_ms();
    let mut timed_out = false;
    let status = loop {
        match child
            .try_wait()
            .map_err(|err| format!("failed to wait for command: {err}"))?
        {
            Some(status) => break status,
            None => {
                if let Some(limit) = timeout {
                    if elapsed_ms(start) >= limit.as_millis() as u64 {
                        timed_out = true;
                        let _ = child.kill();
                        let status = child
                            .wait()
                            .map_err(|err| format!("failed to stop timed out command: {err}"))?;
                        break status;
                    }
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    };

    if timed_out {
        return Ok((String::new(), String::new(), false, true));
    }
    let stdout = stdout_thread
        .join()
        .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
        .unwrap_or_default();
    let stderr = stderr_thread
        .join()
        .map(|bytes| String::from_utf8_lossy(&bytes).to_string())
        .unwrap_or_default();
    Ok((stdout, stderr, status.success(), false))
}

fn within_duration(unit: &UnitDecl) -> Option<Duration> {
    unit.contracts.iter().find_map(|contract| match contract {
        ContractClause::Within { duration, .. } => parse_duration(duration),
        _ => None,
    })
}

fn parse_duration(text: &str) -> Option<Duration> {
    if text.len() < 2 {
        return None;
    }
    let (digits, suffix) = text.split_at(text.len() - 1);
    let amount = digits.parse::<u64>().ok()?;
    match suffix {
        "s" => Some(Duration::from_secs(amount)),
        "m" => Some(Duration::from_secs(amount * 60)),
        "h" => Some(Duration::from_secs(amount * 3600)),
        _ => None,
    }
}

fn arg_for_param(args: &[ArgVal], index: usize, name: &str) -> Value {
    args.iter()
        .find(|arg| arg.name.as_deref() == Some(name))
        .map(|arg| arg.value.clone())
        .or_else(|| args.get(index).map(|arg| arg.value.clone()))
        .unwrap_or(Value::Nothing)
}

fn value_as_string(value: &Value) -> Option<String> {
    match value {
        Value::Text(text) | Value::Word(text) | Value::File(text) | Value::Dir(text) => {
            Some(text.clone())
        }
        _ => None,
    }
}

fn tail_text(text: &str, max: usize) -> String {
    if text.len() <= max {
        text.to_string()
    } else {
        let start = text.len() - max;
        format!("...{}", &text[start..])
    }
}

fn shell_quote(text: &str) -> String {
    let mut out = String::from("'");
    for ch in text.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

fn format_number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{}", value as i64)
    } else {
        value.to_string()
    }
}

fn render_value(value: &Value) -> String {
    match value {
        Value::Nothing => String::new(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => format_number(*value),
        Value::Text(text) | Value::File(text) | Value::Dir(text) | Value::Word(text) => {
            text.clone()
        }
        Value::List(_) | Value::Record(_) => {
            serde_json::to_string(&value_to_json(value)).unwrap_or_default()
        }
    }
}

fn value_to_json(value: &Value) -> JsonValue {
    match value {
        Value::Nothing => JsonValue::Null,
        Value::Bool(value) => JsonValue::Bool(*value),
        Value::Number(value) => serde_json::Number::from_f64(*value)
            .map(JsonValue::Number)
            .unwrap_or(JsonValue::Null),
        Value::Text(text) | Value::File(text) | Value::Dir(text) | Value::Word(text) => {
            JsonValue::String(text.clone())
        }
        Value::List(items) => JsonValue::Array(items.iter().map(value_to_json).collect()),
        Value::Record(fields) => {
            let mut map = serde_json::Map::new();
            for (name, value) in fields {
                map.insert(name.clone(), value_to_json(value));
            }
            JsonValue::Object(map)
        }
    }
}

fn json_to_value(json: &JsonValue, expected: Option<&Type>) -> Value {
    match json {
        JsonValue::Null => Value::Nothing,
        JsonValue::Bool(value) => Value::Bool(*value),
        JsonValue::Number(value) => Value::Number(value.as_f64().unwrap_or(0.0)),
        JsonValue::String(text) => {
            if expected.map(is_closed_set_type).unwrap_or(false) {
                Value::Word(text.clone())
            } else {
                Value::Text(text.clone())
            }
        }
        JsonValue::Array(items) => {
            let elem_expected = match expected {
                Some(Type::List(inner)) => Some(inner.as_ref()),
                _ => None,
            };
            Value::List(
                items
                    .iter()
                    .map(|item| json_to_value(item, elem_expected))
                    .collect(),
            )
        }
        JsonValue::Object(map) => {
            let fields: Vec<Field> = match expected {
                Some(Type::Object(fields)) => fields.clone(),
                _ => Vec::new(),
            };
            let mut out = Vec::new();
            for (name, value) in map {
                let field_expected = fields
                    .iter()
                    .find(|field| &field.name == name)
                    .map(|field| &field.ty);
                out.push((name.clone(), json_to_value(value, field_expected)));
            }
            Value::Record(out)
        }
    }
}

fn is_closed_set_type(ty: &Type) -> bool {
    match ty {
        Type::Word(_) => true,
        Type::Union(members) => members.iter().all(|m| matches!(m, Type::Word(_))),
        _ => false,
    }
}

fn value_to_word(value: &Value) -> Option<String> {
    match value {
        Value::Word(word) | Value::Text(word) => Some(word.clone()),
        _ => None,
    }
}

fn value_eq(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Nothing, Value::Nothing) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => a == b,
        (Value::Text(a) | Value::Word(a), Value::Text(b) | Value::Word(b)) => a == b,
        (Value::File(a) | Value::Dir(a), Value::File(b) | Value::Dir(b)) => a == b,
        (Value::List(a), Value::List(b)) => {
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| value_eq(x, y))
        }
        (Value::Record(a), Value::Record(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|((an, av), (bn, bv))| an == bn && value_eq(av, bv))
        }
        _ => false,
    }
}

fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => Some(*number),
        _ => None,
    }
}

fn is_empty_value(value: &Value) -> bool {
    match value {
        Value::Nothing => true,
        Value::Text(text) | Value::Word(text) => text.is_empty(),
        Value::List(items) => items.is_empty(),
        _ => false,
    }
}

fn fnv1a_hex(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn format_cond(cond: &Cond) -> String {
    match cond {
        Cond::Expr(expr) => format_expr(expr),
        Cond::Not(inner) => format!("not {}", format_cond(inner)),
        Cond::And(left, right) => format!("({}) and ({})", format_cond(left), format_cond(right)),
        Cond::Or(left, right) => format!("({}) or ({})", format_cond(left), format_cond(right)),
        Cond::Compare {
            left, op, right, ..
        } => {
            let op_text = match op {
                CmpOp::Is => "is",
                CmpOp::IsNot => "is not",
                CmpOp::Lt => "<",
                CmpOp::Le => "<=",
                CmpOp::Gt => ">",
                CmpOp::Ge => ">=",
                CmpOp::In => "in",
            };
            format!("{} {} {}", format_expr(left), op_text, format_expr(right))
        }
        Cond::IsEmpty { expr, negated, .. } => {
            if *negated {
                format!("{} is not empty", format_expr(expr))
            } else {
                format!("{} is empty", format_expr(expr))
            }
        }
    }
}

fn format_expr(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::String(template) => format!("\"{}\"", template.raw_display()),
        ExprKind::Number(number) => number.clone(),
        ExprKind::Bool(value) => value.to_string(),
        ExprKind::List(items) => format!(
            "[{}]",
            items
                .iter()
                .map(format_expr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ExprKind::Record(fields) => format!(
            "{{ {} }}",
            fields
                .iter()
                .map(|(name, value)| format!("{name}: {}", format_expr(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ExprKind::Name(name) => name.clone(),
        ExprKind::Field(base, field) => format!("{}.{}", format_expr(base), field),
        ExprKind::Call { name, args } => format!(
            "{}({})",
            name,
            args.iter()
                .map(|arg| match &arg.name {
                    Some(arg_name) => format!("{arg_name}: {}", format_expr(&arg.value)),
                    None => format_expr(&arg.value),
                })
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ExprKind::InlineDo { prompt, .. } => match prompt {
            Prompt::Text(template) => format!("do \"{}\"", template.raw_display()),
            Prompt::File(path) => format!("do @{path}"),
        },
        ExprKind::Ask { prompt, .. } => match prompt {
            Prompt::Text(template) => format!("ask \"{}\"", template.raw_display()),
            Prompt::File(path) => format!("ask @{path}"),
        },
        ExprKind::InlineRun { command, .. } => format!("run \"{}\"", command.raw_display()),
    }
}
