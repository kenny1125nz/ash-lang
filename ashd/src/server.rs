use std::path::PathBuf;
use std::sync::Arc;

fn strip_ansi(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek() {
                Some('[') => {
                    chars.next();
                    while let Some(&n) = chars.peek() {
                        if n.is_ascii_alphabetic() || n == '~' {
                            chars.next();
                            break;
                        }
                        chars.next();
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(&n) = chars.peek() {
                        if n == '\x07' { chars.next(); break; }
                        chars.next();
                    }
                }
                _ => {}
            }
        } else {
            result.push(c);
        }
    }
    result
}

use axum::{
    extract::{ws::{Message, WebSocketUpgrade}, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::broadcast;
use tower_http::services::ServeDir;

use crate::execution_state::{save_execution_store, ExecutionState, ExecutionStore};
use crate::project_watcher::ProjectWatcherManager;
use crate::projects::{
    annotate_tree, build_tree, derive_project_id, read_assignments, read_file_content,
    save_project_to_file, scaffold_project, validate_and_canonicalize, ProjectStore,
};
use crate::registry::ProcessRegistry;

#[derive(Clone)]
pub struct AppState {
    pub projects: Arc<ProjectStore>,
    pub pwa_path: String,
    pub project_watcher: Arc<ProjectWatcherManager>,
    pub process_registry: Arc<ProcessRegistry>,
    pub execution_store: Arc<ExecutionStore>,
    pub telemetry_tx: tokio::sync::broadcast::Sender<String>,
}

#[derive(Deserialize)]
struct OpenProjectPayload {
    path: String,
}

#[derive(Deserialize)]
struct FileQuery {
    path: String,
}

#[derive(Deserialize)]
struct InstructPayload {
    file_path: String,
    line_range: Option<Value>,
    instruction: String,
}

#[derive(Deserialize)]
struct RunPayload {
    task_path: Option<String>,
    container_path: Option<String>,
    agent: Option<String>,
    model: Option<String>,
    actor: Option<String>,
}

fn err_json(code: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<serde_json::Value>) {
    (code, Json(json!({ "error": msg.into() })))
}

pub fn build_router(state: AppState) -> Router {
    let pwa_path = state.pwa_path.clone();
    let pwa_service = ServeDir::new(&pwa_path).append_index_html_on_directories(true);

    Router::new()
        .route("/projects/:id/", get(get_project_tree))
        .route("/projects/:id/file", get(get_file_content))
        .route("/projects/:id/assignments", get(get_assignments))
        .route("/projects/:id/ws", get(ws_handler))
        .route("/projects/:id/instruct", post(instruct_handler))
        .route("/projects/:id/open", post(open_handler))
        .route("/projects/:id/run", post(run_handler))
        .route("/ash/:ash_id/ws", get(ash_ws_handler))
        .route("/projects", get(list_projects))
        .route("/projects", post(open_project))
        .fallback_service(pwa_service)
        .with_state(state)
}

async fn list_projects(
    State(state): State<AppState>,
) -> impl IntoResponse {
    let projects = state.projects.all();
    let mut result = Vec::new();
    for (id, path) in projects {
        if let Ok(tree) = build_tree(&path) {
            result.push(json!({ "id": id, "tree": tree }));
        }
    }
    Json(json!(result)).into_response()
}

async fn get_project_tree(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let path = match state.projects.get(&id) {
        Some(p) => p,
        None => return err_json(StatusCode::NOT_FOUND, "project not found").into_response(),
    };
    match build_tree(&path) {
        Ok(mut tree) => {
            annotate_tree(&mut tree, ".ash", &state.execution_store);
            Json(tree).into_response()
        }
        Err(e) => err_json(StatusCode::NOT_FOUND, e).into_response(),
    }
}

async fn get_file_content(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<FileQuery>,
) -> impl IntoResponse {
    let path = match state.projects.get(&id) {
        Some(p) => p,
        None => return err_json(StatusCode::NOT_FOUND, "project not found").into_response(),
    };
    match read_file_content(&path, &query.path) {
        Ok(content) => (StatusCode::OK, content).into_response(),
        Err(e) => {
            if e.contains("path traversal rejected") || e.contains("must be relative") || e.contains("not a file") {
                err_json(StatusCode::BAD_REQUEST, e).into_response()
            } else if e.contains("failed to read file") {
                err_json(StatusCode::INTERNAL_SERVER_ERROR, e).into_response()
            } else {
                err_json(StatusCode::NOT_FOUND, e).into_response()
            }
        }
    }
}

async fn get_assignments(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let path = match state.projects.get(&id) {
        Some(p) => p,
        None => return err_json(StatusCode::NOT_FOUND, "project not found").into_response(),
    };
    match read_assignments(&path) {
        Ok(content) => {
            let parsed: serde_json::Value =
                serde_json::from_str(&content).unwrap_or(serde_json::json!({}));
            (StatusCode::OK, Json(parsed)).into_response()
        }
        Err(e) => err_json(StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    }
}

async fn ws_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    let project_path = match state.projects.get(&id) {
        Some(p) => p,
        None => {
            return err_json(StatusCode::NOT_FOUND, "project not found").into_response();
        }
    };

    let p_path = project_path.clone();
    let watcher = state.project_watcher.clone();

    ws.on_upgrade(move |socket| handle_ws_stream(socket, id, p_path, watcher))
}

async fn handle_ws_stream(
    mut socket: axum::extract::ws::WebSocket,
    project_id: String,
    project_path: std::path::PathBuf,
    watcher: Arc<ProjectWatcherManager>,
) {
    let mut rx = watcher.subscribe(project_path, &project_id);
    let (mut sender, mut receiver) = socket.split();

    let send_task = tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(msg) => {
                    if let Err(e) = sender
                        .send(Message::Text(msg))
                        .await
                    {
                        log::debug!("ws send error (client gone): {}", e);
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    log::debug!("ws recv lagged {} messages", n);
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    while let Some(msg) = receiver.next().await {
        match msg {
            Ok(Message::Close(_)) => break,
            Err(e) => {
                log::debug!("ws error: {}", e);
                break;
            }
            _ => {}
        }
    }

    send_task.abort();
    watcher.unsubscribe(&project_id);
}

async fn open_project(
    State(state): State<AppState>,
    Json(payload): Json<OpenProjectPayload>,
) -> impl IntoResponse {
    let path = match validate_and_canonicalize(&payload.path) {
        Ok(p) => p,
        Err(e) => return err_json(StatusCode::BAD_REQUEST, e).into_response(),
    };
    if let Err(e) = scaffold_project(&path) {
        return err_json(StatusCode::INTERNAL_SERVER_ERROR, e).into_response();
    }
    let tree = match build_tree(&path) {
        Ok(t) => t,
        Err(e) => return err_json(StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    };
    let id = derive_project_id(&path);
    state.projects.add(id.clone(), path.clone());
    if let Err(e) = save_project_to_file(&id, &path) {
        log::error!("failed to persist project: {}", e);
    }
    Json(json!({ "id": id, "tree": tree })).into_response()
}

async fn instruct_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(payload): Json<InstructPayload>,
) -> impl IntoResponse {
    let project_root = match state.projects.get(&id) {
        Some(p) => p,
        None => return err_json(StatusCode::NOT_FOUND, "project not found").into_response(),
    };

    let file_path = PathBuf::from(&payload.file_path);
    if file_path.is_absolute() {
        return err_json(StatusCode::BAD_REQUEST, "filePath must be relative").into_response();
    }

    let full_path = project_root.join(&file_path);
    let canonical = match full_path.canonicalize() {
        Ok(p) => p,
        Err(_) => return err_json(StatusCode::BAD_REQUEST, "file not found").into_response(),
    };

    let project_canonical = match project_root.canonicalize() {
        Ok(p) => p,
        Err(_) => return err_json(StatusCode::INTERNAL_SERVER_ERROR, "project root inaccessible").into_response(),
    };

    if !canonical.starts_with(&project_canonical) {
        return err_json(StatusCode::BAD_REQUEST, "filePath resolves outside project directory").into_response();
    }

    if !canonical.is_file() {
        return err_json(StatusCode::BAD_REQUEST, "file not found").into_response();
    }

    // Validate line_range if present
    if let Some(ref lr) = payload.line_range {
        match parse_line_range(lr) {
            Ok((start, end)) => {
                if start > end {
                    return err_json(StatusCode::BAD_REQUEST, "lineRange.start must be <= lineRange.end").into_response();
                }
            }
            Err(e) => {
                return err_json(StatusCode::BAD_REQUEST, &e).into_response();
            }
        }
    }

    let instruction = payload.instruction;
    let file_path_str = payload.file_path;
    let project_dir_str = project_canonical.to_string_lossy().to_string();

    let instr = instruction.clone();
    let fpath = file_path_str.clone();

    let mut prompt = instruction;
    if let Some(ref lr) = payload.line_range {
        if let Ok((start, end)) = parse_line_range(lr) {
            prompt = format!("{}\n\nlines {}..{} of {}", prompt, start, end, file_path_str);
        }
    } else {
        prompt = format!("{}\n\nfile: {}", prompt, file_path_str);
    }
    log::info!("instruct: prompt= {}  project_root={} file={}", prompt, project_dir_str, file_path_str);

    let ash_script = format!("do {:?}\n", prompt);
    log::info!("instruct: ash script= {}", ash_script.trim());

    let instruct_agent = std::env::var("ASHD_INSTRUCT_AGENT").unwrap_or_else(|_| "opencode".to_string());
    let watcher = state.project_watcher.clone();
    let pid = id.clone();
    let dir = project_dir_str.clone();

    tokio::spawn(async move {
        log::info!("instruct: spawning ash --agent {} in dir={}", instruct_agent, dir);
        let mut child = match tokio::process::Command::new("ash")
            .arg("--agent")
            .arg(&instruct_agent)
            .current_dir(&dir)
            .env("ASH_LOG", "warn")
            .env("ASH_LOG_FILE", "/dev/stderr")
            .env("PWD", &dir)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                log::error!("instruct: failed to spawn ash: {}", e);
                return;
            }
        };
        log::info!("instruct: ash spawned ok");

        if let Some(mut stdin) = child.stdin.take() {
            match stdin.write_all(ash_script.as_bytes()).await {
                Ok(_) => log::info!("instruct: script written to ash stdin"),
                Err(e) => log::error!("instruct: failed to write to ash stdin: {}", e),
            }
        }

        let mut stderr_buf = String::new();
        if let Some(stderr) = child.stderr.take() {
            let mut reader = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let clean = strip_ansi(&line);
                stderr_buf.push_str(&clean);
                stderr_buf.push('\n');
                let msg = serde_json::to_string(&json!({
                    "op": "instruct_line",
                    "line": clean,
                })).unwrap_or_default();
                watcher.broadcast_to_subscribers(&pid, &msg);
            }
        }

        if let Some(stdout) = child.stdout.take() {
            let mut reader = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let clean = strip_ansi(&line);
                let msg = serde_json::to_string(&json!({
                    "op": "instruct_line",
                    "line": clean,
                })).unwrap_or_default();
                watcher.broadcast_to_subscribers(&pid, &msg);
            }
        }

        let exit_code = child.wait().await.ok().and_then(|s| s.code());
        log::info!("instruct: ash exited with code={:?}", exit_code);
        let msg = serde_json::to_string(&json!({
            "op": "instruct_complete",
            "exit_code": exit_code,
            "stderr": strip_ansi(&stderr_buf),
            "instruction": instr,
            "file_path": fpath,
        })).unwrap_or_default();
        watcher.broadcast_to_subscribers(&pid, &msg);
    });

    Json(json!({ "ok": true })).into_response()
}

fn parse_line_range(val: &serde_json::Value) -> Result<(i64, i64), String> {
    let obj = val.as_object().ok_or_else(|| "lineRange must be an object".to_string())?;
    let start = obj.get("start")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| "lineRange.start must be a number".to_string())?;
    let end = obj.get("end")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| "lineRange.end must be a number".to_string())?;
    Ok((start, end))
}

async fn open_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(payload): Json<OpenProjectPayload>,
) -> impl IntoResponse {
    let project_root = match state.projects.get(&id) {
        Some(p) => p,
        None => return err_json(StatusCode::NOT_FOUND, "project not found").into_response(),
    };

    let requested_path = PathBuf::from(&payload.path);
    if requested_path.is_absolute() {
        return err_json(StatusCode::BAD_REQUEST, "path must be relative").into_response();
    }

    let full_path = project_root.join(&requested_path);
    let canonical = match full_path.canonicalize() {
        Ok(p) => p,
        Err(_) => return err_json(StatusCode::BAD_REQUEST, "path not found").into_response(),
    };

    let project_canonical = match project_root.canonicalize() {
        Ok(p) => p,
        Err(_) => return err_json(StatusCode::INTERNAL_SERVER_ERROR, "project root inaccessible").into_response(),
    };

    if !canonical.starts_with(&project_canonical) {
        return err_json(StatusCode::BAD_REQUEST, "path resolves outside project directory").into_response();
    }

    let target = if canonical.is_dir() {
        canonical.clone()
    } else {
        canonical.parent().map(|p| p.to_path_buf()).unwrap_or(canonical)
    };

    tokio::spawn(async move {
        let cmd = if cfg!(target_os = "windows") {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let _ = std::process::Command::new(cmd)
            .arg(&target)
            .spawn();
    });

    Json(json!({})).into_response()
}

async fn run_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(payload): Json<RunPayload>,
) -> impl IntoResponse {
    let project_root = match state.projects.get(&id) {
        Some(p) => p,
        None => return err_json(StatusCode::NOT_FOUND, "project not found").into_response(),
    };

    // Validate: at least one of task_path, container_path, or actor must be present
    let has_task = payload.task_path.is_some();
    let has_container = payload.container_path.is_some();
    let has_actor = payload.actor.is_some();
    if !has_task && !has_container && !has_actor {
        return err_json(StatusCode::BAD_REQUEST, "at least one of task_path, container_path, or actor must be provided").into_response();
    }

    // When no actor, original validation applies: exactly one of task_path or container_path
    if !has_actor && has_task == has_container {
        return err_json(StatusCode::BAD_REQUEST, "exactly one of task_path or container_path must be provided").into_response();
    }

    // When actor is present, task_path and container_path are mutually exclusive
    if has_actor && has_task && has_container {
        return err_json(StatusCode::BAD_REQUEST, "task_path and container_path are mutually exclusive").into_response();
    }

    let project_canonical = match project_root.canonicalize() {
        Ok(p) => p,
        Err(_) => return err_json(StatusCode::INTERNAL_SERVER_ERROR, "project root inaccessible").into_response(),
    };

    let task_id = uuid::Uuid::new_v4().to_string();
    let mut cmd = tokio::process::Command::new("ash");

    // Resolve actor file path if specified
    let mut actor_abs_str: Option<String> = None;
    if let Some(ref actor) = payload.actor {
        if actor.starts_with("..") || actor.contains("/../") {
            return err_json(StatusCode::BAD_REQUEST, "actor path must not traverse outside project directory").into_response();
        }

        let actor_relative = PathBuf::from(".ash").join(actor);
        let actor_full = project_root.join(&actor_relative);
        let actor_full = if actor_full.extension().is_none() {
            let mut p = actor_full;
            p.set_extension("md");
            p
        } else {
            actor_full
        };

        let actor_canonical = match actor_full.canonicalize() {
            Ok(p) => p,
            Err(_) => return err_json(StatusCode::BAD_REQUEST, format!("actor file not found: {}", actor)).into_response(),
        };

        let actors_dir = project_root.join(".ash").join("actors");
        let actors_canonical = match actors_dir.canonicalize() {
            Ok(p) => p,
            Err(_) => return err_json(StatusCode::BAD_REQUEST, ".ash/actors/ directory does not exist").into_response(),
        };

        if !actor_canonical.starts_with(&actors_canonical) {
            return err_json(StatusCode::BAD_REQUEST, "actor path must be under .ash/actors/").into_response();
        }

        let abs = actor_canonical.to_string_lossy().to_string();
        cmd.arg("--actor");
        cmd.arg(&abs);
        actor_abs_str = Some(abs);
    }

    // Resolve positional path (task_path or container_path) if present
    let rel_path: String;
    let abs_path_str: String;

    if has_task {
        let val = payload.task_path.as_deref().unwrap().to_string();
        let rel_buf = PathBuf::from(&val);
        if rel_buf.is_absolute() {
            return err_json(StatusCode::BAD_REQUEST, "path must be relative").into_response();
        }
        let full = project_root.join(&rel_buf);
        let canonical = match full.canonicalize() {
            Ok(p) => p,
            Err(_) => return err_json(StatusCode::BAD_REQUEST, format!("path does not exist: {}", val)).into_response(),
        };
        if !canonical.starts_with(&project_canonical) {
            return err_json(StatusCode::BAD_REQUEST, "path resolves outside project directory").into_response();
        }
        abs_path_str = canonical.to_string_lossy().to_string();
        cmd.arg(&abs_path_str);
        rel_path = val;
    } else if has_container {
        let val = payload.container_path.as_deref().unwrap().to_string();
        let rel_buf = PathBuf::from(&val);
        if rel_buf.is_absolute() {
            return err_json(StatusCode::BAD_REQUEST, "path must be relative").into_response();
        }
        let full = project_root.join(&rel_buf);
        let canonical = match full.canonicalize() {
            Ok(p) => p,
            Err(_) => return err_json(StatusCode::BAD_REQUEST, format!("path does not exist: {}", val)).into_response(),
        };
        if !canonical.starts_with(&project_canonical) {
            return err_json(StatusCode::BAD_REQUEST, "path resolves outside project directory").into_response();
        }
        abs_path_str = canonical.to_string_lossy().to_string();
        cmd.arg(&abs_path_str);
        rel_path = val;
    } else {
        // actor-only mode: use actor value for tracking
        rel_path = format!(".ash/{}", payload.actor.as_deref().unwrap());
        abs_path_str = actor_abs_str.clone().unwrap_or_default();
    }

    // Build --agent <agent>:<model> if agent is set
    if let Some(ref agent) = payload.agent {
        let agent_arg = match payload.model {
            Some(ref model) => format!("{}:{}", agent, model),
            None => agent.clone(),
        };
        cmd.arg("--agent");
        cmd.arg(&agent_arg);
    }

    // Capture stdout and stderr
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    // Create and register execution state
    let mut exec_state = ExecutionState::new(task_id.clone(), rel_path.to_string());
    exec_state.status = "pending".into();
    state.execution_store.set(exec_state);
    save_execution_store(&project_canonical, &state.execution_store);

    // Register in process registry
    let registry = state.process_registry.clone();
    let reg_id = task_id.clone();
    let reg_path = abs_path_str.clone();
    let (_tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    registry.update(reg_id, "pending".into(), reg_path, _tx);

    let pid = task_id.clone();
    let exec_store = state.execution_store.clone();
    let proj_root = project_canonical.clone();
    let started_at = chrono::Utc::now();
    let pid = task_id.clone();
    let project_id = id.clone();
    let watcher = state.project_watcher.clone();
    tokio::spawn(async move {
        // Update to running
        {
            let mut s = exec_store.get(&pid).unwrap_or_else(|| ExecutionState::new(pid.clone(), rel_path.to_string()));
            s.status = "running".into();
            s.started_at = Some(started_at);
            exec_store.set(s);
            save_execution_store(&proj_root, &exec_store);
            broadcast_status_patch(&watcher, &project_id, &rel_path, "running");
        }

        let result = cmd.spawn();
        match result {
            Ok(mut child) => {
                let stdout = child.stdout.take();
                let stderr = child.stderr.take();

                let stdout_content = if let Some(mut out) = stdout {
                    let mut buf = String::new();
                    use tokio::io::AsyncReadExt;
                    out.read_to_string(&mut buf).await.unwrap_or(0);
                    Some(buf)
                } else {
                    None
                };

                let stderr_content = if let Some(mut err) = stderr {
                    let mut buf = String::new();
                    use tokio::io::AsyncReadExt;
                    err.read_to_string(&mut buf).await.unwrap_or(0);
                    Some(buf)
                } else {
                    None
                };

                let exit_code = child.wait().await.ok().map(|s| s.code().unwrap_or(-1));

                let finished_at = chrono::Utc::now();
                let status = match exit_code {
                    Some(0) => "passed",
                    _ => "failed",
                };

                let mut s = exec_store.get(&pid).unwrap_or_else(|| ExecutionState::new(pid.clone(), rel_path.to_string()));
                s.status = status.into();
                s.finished_at = Some(finished_at);
                s.exit_code = exit_code;
                s.stdout = stdout_content;
                s.stderr = stderr_content;
                exec_store.set(s);
                save_execution_store(&proj_root, &exec_store);
                broadcast_status_patch(&watcher, &project_id, &rel_path, status);
            }
            Err(e) => {
                log::error!("failed to spawn ash for {}: {}", pid, e);
                let finished_at = chrono::Utc::now();
                let mut s = exec_store.get(&pid).unwrap_or_else(|| ExecutionState::new(pid.clone(), rel_path.to_string()));
                s.status = "failed".into();
                s.finished_at = Some(finished_at);
                s.stderr = Some(format!("spawn error: {}", e));
                exec_store.set(s);
                save_execution_store(&proj_root, &exec_store);
                broadcast_status_patch(&watcher, &project_id, &rel_path, "failed");
            }
        }
    });

    Json(json!({ "task_id": task_id })).into_response()
}

async fn ash_ws_handler(
    State(state): State<AppState>,
    Path(ash_id): Path<String>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    let mut rx = state.telemetry_tx.subscribe();

    ws.on_upgrade(move |mut socket| async move {
        let (mut sender, mut receiver) = socket.split();

        let send_task = tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(msg) => {
                        if let Err(e) = sender
                            .send(Message::Text(msg))
                            .await
                        {
                            log::debug!("telemetry ws send error: {}", e);
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        });

        while let Some(msg) = receiver.next().await {
            match msg {
                Ok(Message::Close(_)) => break,
                _ => {}
            }
        }
        send_task.abort();
    })
}

fn broadcast_status_patch(watcher: &Arc<ProjectWatcherManager>, project_id: &str, rel_path: &str, status: &str) {
    // rel_path is like .ash/action-plan/01-task.md
    // Convert to JSON Pointer path: remove .ash/ prefix, add /status
    let path = rel_path
        .strip_prefix(".ash/")
        .unwrap_or(rel_path);
    let json_pointer = format!("/{}/status", path);
    let msg = serde_json::to_string(&json!({
        "op": "replace",
        "path": json_pointer,
        "value": status,
    })).unwrap_or_default();
    watcher.broadcast_to_subscribers(project_id, &msg);
}

pub async fn start_http_server(listen: &str, state: AppState) -> anyhow::Result<()> {
    let router = build_router(state);
    let listener = tokio::net::TcpListener::bind(listen).await?;
    log::info!("HTTP server listening on {}", listen);
    axum::serve(listener, router).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::project_watcher::ProjectWatcherManager;
    use crate::projects::{self, ProjectStore};
    use std::sync::Arc;
    use super::*;

    fn setup(tmp: &std::path::Path) {
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("f.md"), "x").unwrap();
    }

    #[tokio::test]
    async fn test_file_change_to_ws_message() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-file-change");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        setup(&tmp);

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let mut rx = watcher.subscribe(tmp.clone(), &project_id);
        std::fs::write(tmp.join(".ash").join("goal").join("f.md"), "updated").unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        let result = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
        assert!(result.is_ok(), "timeout waiting for update message");
        match result.unwrap() {
            Ok(msg) => {
                let parsed: serde_json::Value = serde_json::from_str(&msg).unwrap();
                assert_eq!(parsed["op"], "update");
                assert_eq!(parsed["path"], ".ash/goal/f.md");
                assert_eq!(parsed["value"], "updated");
            }
            Err(e) => panic!("recv error: {:?}", e),
        }

        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_create_file_sends_tree_patch() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-create");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        setup(&tmp);

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let mut rx = watcher.subscribe(tmp.clone(), &project_id);
        std::fs::write(tmp.join(".ash").join("goal").join("new.md"), "new").unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        let result = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
        assert!(result.is_ok(), "timeout waiting for tree create message");
        match result.unwrap() {
            Ok(msg) => {
                let parsed: serde_json::Value = serde_json::from_str(&msg).unwrap();
                assert_eq!(parsed["op"], "tree");
                assert_eq!(parsed["action"], "create");
                assert_eq!(parsed["path"], ".ash/goal/new.md");
                assert_eq!(parsed["node"]["name"], "new.md");
            }
            Err(e) => panic!("recv error: {:?}", e),
        }

        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_delete_file_sends_tree_patch() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-delete");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        setup(&tmp);

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let file = tmp.join(".ash").join("goal").join("f.md");
        let _ = std::fs::write(&file, "x");

        let mut rx = watcher.subscribe(tmp.clone(), &project_id);
        std::fs::remove_file(&file).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        let result = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
        assert!(result.is_ok(), "timeout waiting for tree delete message");
        match result.unwrap() {
            Ok(msg) => {
                let parsed: serde_json::Value = serde_json::from_str(&msg).unwrap();
                assert_eq!(parsed["op"], "tree");
                assert_eq!(parsed["action"], "delete");
                assert_eq!(parsed["path"], ".ash/goal/f.md");
            }
            Err(e) => panic!("recv error: {:?}", e),
        }

        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_outside_project_no_message() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-outside");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let mut rx = watcher.subscribe(tmp.clone(), &project_id);
        // Write to a COMPLETELY DIFFERENT directory (outside the project root)
        let outside_dir = std::env::temp_dir().join("ashd-ws-test-outside-other");
        let _ = std::fs::create_dir_all(&outside_dir);
        std::fs::write(outside_dir.join("other.md"), "outside").unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;

        let result = tokio::time::timeout(std::time::Duration::from_millis(500), rx.recv()).await;
        assert!(result.is_err(), "no message should arrive for files outside the project");

        let _ = std::fs::remove_dir_all(&outside_dir);
        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_broadcast_to_multiple_subscribers() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-broadcast");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        setup(&tmp);

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let mut rx1 = watcher.subscribe(tmp.clone(), &project_id);
        let mut rx2 = watcher.subscribe(tmp.clone(), &project_id);

        std::fs::write(tmp.join(".ash").join("goal").join("f.md"), "broadcast").unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        for (i, rx) in [&mut rx1, &mut rx2].iter_mut().enumerate() {
            let result = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
            assert!(result.is_ok(), "subscriber {} should receive a message", i);
        }

        watcher.unsubscribe(&project_id);
        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_disconnect_cleanup_stops_watcher() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-disconnect");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let rx = watcher.subscribe(tmp.clone(), &project_id);
        assert!(watcher.is_watching(&project_id), "watcher should exist after subscribe");

        // Disconnect
        drop(rx);
        watcher.unsubscribe(&project_id);

        // After disconnect, watcher should be stopped
        assert!(!watcher.is_watching(&project_id), "watcher should be removed after last disconnect");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_rename_file_sends_rename_patch() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-rename");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("old.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let mut rx = watcher.subscribe(tmp.clone(), &project_id);
        std::fs::rename(
            tmp.join(".ash").join("goal").join("old.md"),
            tmp.join(".ash").join("goal").join("new.md"),
        )
        .unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        let mut found_rename = false;
        loop {
            let result = tokio::time::timeout(std::time::Duration::from_millis(500), rx.recv()).await;
            match result {
                Ok(Ok(msg)) => {
                    let parsed: serde_json::Value = serde_json::from_str(&msg).unwrap();
                    if parsed["op"] == "tree" && parsed["action"] == "rename" {
                        found_rename = true;
                        break;
                    }
                }
                _ => break,
            }
        }
        // On platforms without rename detection, rename may appear as create+delete.
        // This test verifies the handler accepts the rename event when available.
        assert!(found_rename, "rename event should be detected on Linux with inotify");

        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_create_directory_sends_tree_patch() {
        let tmp = std::env::temp_dir().join("ashd-ws-test-mkdir");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        setup(&tmp);

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();

        let mut rx = watcher.subscribe(tmp.clone(), &project_id);
        std::fs::create_dir(tmp.join(".ash").join("design")).unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        let result = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv()).await;
        assert!(result.is_ok(), "timeout waiting for directory create message");
        match result.unwrap() {
            Ok(msg) => {
                let parsed: serde_json::Value = serde_json::from_str(&msg).unwrap();
                assert_eq!(parsed["op"], "tree");
                assert_eq!(parsed["action"], "create");
                assert_eq!(parsed["path"], ".ash/design");
                assert!(parsed["node"]["children"].is_array(), "directory node should have children array");
            }
            Err(e) => panic!("recv error: {:?}", e),
        }

        watcher.unsubscribe(&project_id);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_instruct_valid_dispatch_spawns_opencode() {
        let tmp = std::env::temp_dir().join("ashd-test-instruct-valid");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        let file_path = tmp.join(".ash").join("goal").join("test.md");
        std::fs::write(&file_path, "content").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = InstructPayload {
            file_path: ".ash/goal/test.md".into(),
            line_range: Some(json!({ "start": 1, "end": 5 })),
            instruction: "fix typo".into(),
        };

        let resp = instruct_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 200);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_instruct_outside_project_rejected() {
        let tmp = std::env::temp_dir().join("ashd-test-instruct-outside");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = InstructPayload {
            file_path: "../outside.md".into(),
            line_range: Some(json!({ "start": 1, "end": 5 })),
            instruction: "fix".into(),
        };

        let resp = instruct_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 400);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_instruct_file_not_found_rejected() {
        let tmp = std::env::temp_dir().join("ashd-test-instruct-notfound");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("real.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = InstructPayload {
            file_path: ".ash/goal/nonexistent.md".into(),
            line_range: Some(json!({ "start": 1, "end": 5 })),
            instruction: "fix".into(),
        };

        let resp = instruct_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 400);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_instruct_range_invalid_rejected() {
        let tmp = std::env::temp_dir().join("ashd-test-instruct-range");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("f.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = InstructPayload {
            file_path: ".ash/goal/f.md".into(),
            line_range: Some(json!({ "start": 5, "end": 2 })),
            instruction: "fix".into(),
        };

        let resp = instruct_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 400);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_instruct_range_non_numeric_rejected() {
        let tmp = std::env::temp_dir().join("ashd-test-instruct-nonnumeric");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("f.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = InstructPayload {
            file_path: ".ash/goal/f.md".into(),
            line_range: Some(json!({ "start": "abc", "end": 10 })),
            instruction: "fix".into(),
        };

        let resp = instruct_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 400);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_open_valid_file() {
        let tmp = std::env::temp_dir().join("ashd-test-open-valid");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("f.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = OpenProjectPayload { path: ".ash/goal/f.md".into() };
        let resp = open_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 200);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_open_outside_project_rejected() {
        let tmp = std::env::temp_dir().join("ashd-test-open-outside");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("f.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = OpenProjectPayload { path: "../outside.md".into() };
        let resp = open_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 400);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_minimal_task_path() {
        let tmp = std::env::temp_dir().join("ashd-test-run-minimal");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("t.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = RunPayload {
            task_path: Some(".ash/goal/t.md".into()),
            container_path: None,
            agent: None,
            model: None,
            actor: None,
        };

        let resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 200);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_path_traversal_rejected() {
        let tmp = std::env::temp_dir().join("ashd-test-run-traversal");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("t.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = RunPayload {
            task_path: Some("../../etc/passwd".into()),
            container_path: None,
            agent: None,
            model: None,
            actor: None,
        };

        let resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 400);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_agent_model() {
        let tmp = std::env::temp_dir().join("ashd-test-run-agent");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("t.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = RunPayload {
            task_path: Some(".ash/goal/t.md".into()),
            container_path: None,
            agent: Some("echo".into()),
            model: Some("gpt-4".into()),
            actor: None,
        };

        let resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 200);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_both_paths_rejected() {
        let tmp = std::env::temp_dir().join("ashd-test-run-both");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("t.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let reg = Arc::new(crate::registry::ProcessRegistry::new());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: reg,
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = RunPayload {
            task_path: Some(".ash/goal/t.md".into()),
            container_path: Some(".ash/goal/".into()),
            agent: None,
            model: None,
            actor: None,
        };

        let resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 400);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_actor_with_container_path() {
        let tmp = std::env::temp_dir().join("ashd-test-run-actor-container");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("t.md"), "x").unwrap();
        std::fs::create_dir_all(tmp.join(".ash").join("actors").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("actors").join("goal").join("review.md"),
            "---\nagent: echo\n---\nReview").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let reg = Arc::new(crate::registry::ProcessRegistry::new());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: reg,
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = RunPayload {
            task_path: None,
            container_path: Some(".ash/goal/".into()),
            agent: None,
            model: None,
            actor: Some("actors/goal/review".into()),
        };

        let resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 200);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_actor_with_task_path() {
        let tmp = std::env::temp_dir().join("ashd-test-run-actor-task");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("01-task.md"), "# task").unwrap();
        std::fs::create_dir_all(tmp.join(".ash").join("actors").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("actors").join("goal").join("validate.md"),
            "---\nagent: echo\n---\nReview task").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let reg = Arc::new(crate::registry::ProcessRegistry::new());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: reg,
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = RunPayload {
            task_path: Some(".ash/goal/01-task.md".into()),
            container_path: None,
            agent: None,
            model: None,
            actor: Some("actors/goal/validate".into()),
        };

        let resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 200);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_registers_in_process_registry() {
        let tmp = std::env::temp_dir().join("ashd-test-run-registry");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("t.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let reg = Arc::new(crate::registry::ProcessRegistry::new());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: reg.clone(),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = RunPayload {
            task_path: Some(".ash/goal/t.md".into()),
            container_path: None,
            agent: None,
            model: None,
            actor: None,
        };

        let count_before = reg.len();
        let _resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        let count_after = reg.len();

        assert_eq!(count_after, count_before + 1, "process should be registered in ProcessRegistry");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_empty_project_shows_no_status() {
        let tmp = std::env::temp_dir().join("ashd-test-empty-status");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("action-plan")).unwrap();
        std::fs::write(tmp.join(".ash").join("action-plan").join("01-file.md"), "x").unwrap();

        // Build tree and annotate with empty store
        let mut tree = crate::projects::build_tree(&tmp).expect("tree should build");
        let store = crate::execution_state::ExecutionStore::new();
        crate::projects::annotate_tree(&mut tree, ".ash", &store);

        // Walk the tree and check action-plan leaves have no status
        fn check(tree: &crate::projects::TreeNode) {
            if let Some(ref children) = tree.children {
                for child in children {
                    check(child);
                }
            } else if tree.name.ends_with(".md") {
                assert!(tree.status.is_none(), "leaf should have no status on clean project");
            }
        }
        check(&tree);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_lifecycle_via_execution_store() {
        let tmp = std::env::temp_dir().join("ashd-test-lifecycle");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("action-plan")).unwrap();
        std::fs::write(tmp.join(".ash").join("action-plan").join("01-task.md"), "# t").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());

        let exec_store = Arc::new(crate::execution_state::ExecutionStore::new());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: ProjectWatcherManager::new(),
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: exec_store.clone(),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        // Simulate lifecycle: pending → running → passed
        let mut s = crate::execution_state::ExecutionState::new("t1".into(), ".ash/action-plan/01-task.md".into());
        s.status = "pending".into();
        exec_store.set(s);

        // Check tree shows pending
        let mut tree = crate::projects::build_tree(&tmp).unwrap();
        crate::projects::annotate_tree(&mut tree, ".ash", &exec_store);
        fn find_status(tree: &crate::projects::TreeNode) -> Option<String> {
            if let Some(ref children) = tree.children {
                for child in children {
                    if let Some(s) = find_status(child) {
                        return Some(s);
                    }
                }
                None
            } else {
                tree.status.clone()
            }
        }
        assert_eq!(find_status(&tree).as_deref(), Some("pending"));

        // Update to running
        let mut s = exec_store.get("t1").unwrap();
        s.status = "running".into();
        s.started_at = Some(chrono::Utc::now());
        exec_store.set(s);

        let mut tree = crate::projects::build_tree(&tmp).unwrap();
        crate::projects::annotate_tree(&mut tree, ".ash", &exec_store);
        assert_eq!(find_status(&tree).as_deref(), Some("running"));

        // Update to passed
        let mut s = exec_store.get("t1").unwrap();
        s.status = "passed".into();
        s.finished_at = Some(chrono::Utc::now());
        s.exit_code = Some(0);
        exec_store.set(s);

        let mut tree = crate::projects::build_tree(&tmp).unwrap();
        crate::projects::annotate_tree(&mut tree, ".ash", &exec_store);
        assert_eq!(find_status(&tree).as_deref(), Some("passed"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_persistence_roundtrip() {
        let tmp = std::env::temp_dir().join("ashd-test-persistence-rt");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("action-plan")).unwrap();

        let exec_store = Arc::new(crate::execution_state::ExecutionStore::new());
        let mut s = crate::execution_state::ExecutionState::new("t1".into(), ".ash/action-plan/01.md".into());
        s.status = "passed".into();
        s.exit_code = Some(0);
        s.started_at = Some(chrono::Utc::now());
        s.finished_at = Some(chrono::Utc::now());
        exec_store.set(s);

        // Save to disk
        crate::execution_state::save_execution_store(&tmp, &exec_store);

        // Simulate restart: create new store and load from disk
        let loaded_store = crate::execution_state::load_execution_store(&tmp);
        let loaded = loaded_store.get("t1");
        assert!(loaded.is_some(), "state should survive restart");
        assert_eq!(loaded.unwrap().status, "passed");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_get_assignments_file_present() {
        let tmp = std::env::temp_dir().join("ashd-test-get-assignments");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash")).unwrap();
        std::fs::write(
            tmp.join(".ash").join(".assignments.json"),
            r#"{"actors/brainstorming/01-assess.md": ["Goal", "Design"]}"#,
        )
        .unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: ProjectWatcherManager::new(),
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let resp = get_assignments(State(state), Path(project_id)).await.into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let assignments = json.as_object().unwrap();
        assert_eq!(
            assignments["actors/brainstorming/01-assess.md"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect::<Vec<_>>(),
            vec!["Goal", "Design"]
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_get_assignments_file_absent() {
        let tmp = std::env::temp_dir().join("ashd-test-get-assignments-absent");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash")).unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: ProjectWatcherManager::new(),
            process_registry: Arc::new(crate::registry::ProcessRegistry::new()),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let resp = get_assignments(State(state), Path(project_id)).await.into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert!(json.as_object().unwrap().is_empty());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_actor_only_self_contained() {
        let tmp = std::env::temp_dir().join("ashd-test-run-actor-only");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("actors").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("actors").join("goal").join("scaffold.md"),
            "---\nagent: echo\nsource: [goal]\n---\nScaffold").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let reg = Arc::new(crate::registry::ProcessRegistry::new());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: reg,
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = RunPayload {
            task_path: None,
            container_path: None,
            agent: None,
            model: None,
            actor: Some("actors/goal/scaffold".into()),
        };

        let resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 200);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_invalid_actor_path_rejected() {
        let tmp = std::env::temp_dir().join("ashd-test-invalid-actor");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("actors")).unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let reg = Arc::new(crate::registry::ProcessRegistry::new());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: reg,
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        // Traversal attempt
        let payload = RunPayload {
            task_path: None,
            container_path: None,
            agent: None,
            model: None,
            actor: Some("../outside/script.md".into()),
        };

        let resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 400);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_actor_nonexistent_file_rejected() {
        let tmp = std::env::temp_dir().join("ashd-test-nonexistent-actor");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("actors")).unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let reg = Arc::new(crate::registry::ProcessRegistry::new());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: reg,
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = RunPayload {
            task_path: None,
            container_path: None,
            agent: None,
            model: None,
            actor: Some("actors/action-plan/implement".into()),
        };

        let resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 400);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_run_backward_compat_task_path_only() {
        let tmp = std::env::temp_dir().join("ashd-test-backward-task");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".ash").join("goal")).unwrap();
        std::fs::write(tmp.join(".ash").join("goal").join("t.md"), "x").unwrap();

        let project_id = projects::derive_project_id(&tmp);
        let store = Arc::new(ProjectStore::new());
        store.add(project_id.clone(), tmp.clone());
        let watcher = ProjectWatcherManager::new();
        let reg = Arc::new(crate::registry::ProcessRegistry::new());
        let state = AppState {
            projects: store,
            pwa_path: "./pwa".into(),
            project_watcher: watcher,
            process_registry: reg.clone(),
            execution_store: Arc::new(crate::execution_state::ExecutionStore::new()),
            telemetry_tx: tokio::sync::broadcast::channel(256).0,
        };

        let payload = RunPayload {
            task_path: Some(".ash/goal/t.md".into()),
            container_path: None,
            agent: None,
            model: None,
            actor: None,
        };

        let resp = run_handler(State(state), Path(project_id), Json(payload)).await
            .into_response();
        assert_eq!(resp.status(), 200);

        // Verify task_id is returned
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert!(json.get("task_id").and_then(|v| v.as_str()).is_some(), "task_id should be returned");

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
