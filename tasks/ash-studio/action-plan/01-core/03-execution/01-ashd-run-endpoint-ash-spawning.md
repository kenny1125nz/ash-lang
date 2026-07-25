# 01 — ashd: POST /projects/{id}/run + ash spawning

**Source:** master-plan/01-core.md — Phase 3: Execution
**Depends on:** Phase 1 / 01
**Estimated size:** ~300 LOC

## Goal

Add the execution endpoint to ashd. Spawns ash instances for task execution.

## Builds

- `POST /projects/{id}/run` accepts a rich payload with: task path (or container path for actor sets), agent override, model override, actor set name. Determines whether this is a task run or an actor set run from the payload.
- Spawns an ash instance as a subprocess with appropriate CLI arguments derived from the payload. Captures stdout, stderr, and exit code.
- Returns `{ "ok": true, "task_id": "t42" }` immediately — execution is asynchronous.
- The payload schema is modeled based on ash's current CLI interface. Documented as v1 — expected to evolve as the ashd-ash protocol stabilizes.

## Acceptance Criteria

1. `curl POST /projects/{id}/run -d '{"task_path":"ash/action-plan/01-core/01-task.md"}'` returns `{"ok":true,"data":{"task_id":"<uuid>"}}` immediately (response time under 50ms from receiving the request). The ash process is spawned asynchronously — the HTTP response does not wait for ash to complete.

2. `curl POST /projects/{id}/run -d '{"task_path":"ash/action-plan/nonexistent.md"}'` returns `{"ok":false,"error":"..."}` — no process is spawned.

3. `curl POST /projects/{id}/run -d '{"task_path":"ash/action-plan/01-core/01-task.md","agent":"echo","model":"gpt-4"}'` spawns ash with `--agent echo:gpt-4` in its CLI arguments. The spawned ash process is visible in the OS process table with those flags.

4. `curl POST /projects/{id}/run -d '{"container_path":"ash/action-plan/01-core/","actor_set":"planner"}'` spawns ash with the directory path as first positional arg and `--actors <resolved-actor-set-directory>` — the command targets a container (directory) run, not a single file.

5. Two concurrent POSTs to the same project (simulated with two parallel curl calls) return two different, unique task_ids and spawn two independent ash processes. Killing one does not affect the other.

## Unit Tests

- **Minimal payload:** POST with only `task_path` → ash CLI constructed as `ash <absolute-task-path>` (no extra flags). Verifies the simplest valid invocation maps correctly to the ash binary's positional argument convention (`ash/src/main.rs:385-404`).

- **Agent+model override:** POST with `agent:"my-agent"`, `model:"deep-model"` → ash CLI includes `--agent my-agent:deep-model`. Verifies the `agent:model` colon-joined format matches what ash's main.rs expects at line 347-351.

- **Actor set run with container path:** POST with `container_path` and `actor_set:"quality"` → ash CLI is `ash <absolute-container-path> --actors <project-root>/ash/actors/quality/`. Verifies actor set name resolves to a top-level actors subdirectory. Also verify that omitting `actor_set` while providing `container_path` still spawns ash (directories are valid ash targets) without `--actors`.

- **Path traversal rejection:** POST with `task_path:"../../etc/passwd"` → error response, no process spawned. Verifies the endpoint validates paths are within the project's ash/ directory, matching the same security boundary established in Phase 1 / 01.

## Key Interfaces / Data Structures

This endpoint is consumed by task 03 (studio run buttons) and its task_id is used by task 02 (execution state persistence).

**Request** — `POST /projects/{id}/run` (Content-Type: application/json):

```jsonc
{
  // Exactly one of task_path or container_path required:
  "task_path": "ash/action-plan/01-core/01-task.md",  // relative to project root
  "container_path": "ash/action-plan/01-core/",        // relative to project root

  // All optional:
  "agent": "echo",           // defaults to ash default (no flag passed)
  "model": "gpt-4",          // omitted if agent not set; else paired as --agent agent:model
  "actor_set": "planner",    // resolves to ash/actors/planner/ under project root; passed as --actors <path>
}
```

The payload schema is v1 — it mirrors ash's current CLI surface (`ash/src/main.rs:326-362`). `task_path` triggers a single-file ash run; `container_path` triggers a directory (tree) run. When both are absent or both present, the request is rejected.

**Response** (success):

```jsonc
{
  "ok": true,
  "data": {
    "task_id": "550e8400-e29b-41d4-a716-446655440000"  // UUID v4
  }
}
```

**Response** (error):

```jsonc
{
  "ok": false,
  "error": "task_path does not exist: ash/action-plan/nonexistent.md"
}
```

**task_id naming:** UUID v4. Downstream tasks (02, 03, 04) reference processes by this ID.

## Not in Scope

- **Execution state persistence** — writing task status/history to disk so it survives ashd restarts. Handled by **02** (ashd: execution state persistence).
- **Status lifecycle tracking** — transitioning task_id state from pending → running → passed/failed, capturing exit codes, stdout, stderr. Handled by **02**.
- **Status included in `GET /projects/{id}` tree responses** — embedding per-node status in the tree JSON. Handled by **02**.
- **WebSocket status push patches** — ashd sending `{"op":"replace","path":"/action-plan/.../status","value":"running"}` via the Phase 2 WS endpoint. Handled by **04** (execution status in WS patches). This task spawns the process; it does not wire its status into the WS pipeline.
- **Studio run buttons and tree status indicators** — the "▶" button, spinner, status icons (○, ⟳, ✓, ✗), execution banner, status bar counter. Handled by **03** (studio run buttons + tree status indicators).
- **Cancel/query execution** — `POST /projects/{id}/run` is run-only in this task. The master plan states cancel and query use "the same endpoint with different method/payload" but that scope belongs to a later phase when the ashd-ash protocol stabilizes (see design doc `/tech-decisions.md` section 1a).
- **Actor set validation** — this task resolves `actor_set` to a directory path and passes it; it does not validate that the directory exists or contains valid actor files. Validation belongs to the actor management phase (Phase 5).

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- None.

**Specific context:**
- Depends on Phase 1 / 01 (web server infrastructure). Testable without studio.
- Ash is spawned as a subprocess; the studio does not need to know about the CLI interface.
- Payload schema is v1 — may evolve. Uses ash's current CLI interface as reference.
- Execution state tracking is handled by 02.

**ash CLI construction from payload:**

| Payload field | ash CLI result |
|---|---|
| `task_path` | First positional arg = absolute path to the task file |
| `container_path` | First positional arg = absolute path to the container directory |
| `agent` + `model` | `--agent <agent>:<model>` (colon-joined, one flag) |
| `actor_set` | `--actors <project-root>/ash/actors/<actor_set>/` |

The spawned ash process has its stdout and stderr captured (piped). The child process handle is stored for downstream status tracking (02).
