# 02 — ashd: execution state persistence

**Source:** master-plan/01-core.md — Phase 3: Execution
**Depends on:** 01
**Estimated size:** ~200 LOC

## Goal

Track execution state in ashd so it survives restarts and can be served to the studio.

## Builds

- In-process state store mapping task_id → { status, started_at, finished_at, exit_code, stdout, stderr, actor_results }.
- Status lifecycle: pending → running → passed | failed. Actor results populated as telemetry arrives (`02-operations` detail).
- Persistence: write state to a flat JSON file within the project's `ash/` directory. Read on ashd startup. Deliberately simple — embedded DB can replace it later. File is a runtime artifact, gitignored within `ash/`.
- State included in `GET /projects/{id}` tree response: each action plan leaf carries its current status and last-run metadata.

## Tests

- Spawn task → status transitions through lifecycle
- Restart ashd → tree returns persisted status
- Run second task → history preserved

## Acceptance Criteria

1. After `POST /projects/{id}/run` returns a `task_id`, `GET /projects/{id}` includes that task_id's node in the tree response with `status: "pending"` — without a task having been run, no action-plan leaf carries status at all.

2. When a task's spawned ash process starts (process running), the tree response for that leaf shows `status: "running"` and `started_at` is populated. When the process exits with code 0, the status transitions to `"passed"` with `finished_at` and `exit_code: 0`. When it exits non-zero, status is `"failed"` with `exit_code` set to the actual code.

3. Kill ashd, restart it, and `GET /projects/{id}` returns the same status and last-run metadata for all previously-executed tasks — no data loss across ashd restarts.

4. Run task A then task B on the same project. `GET /projects/{id}` returns both with their individual statuses and metadata. Task A's history is not overwritten by task B's execution.

## Unit Tests

- **State machine lifecycle:** spawn a task via POST /run, poll GET /projects/{id} every 100ms with a timeout of 10s. Assert the leaf transitions through pending → running → passed (or failed, for a deliberately-failing task). Guards that the status lifecycle advances correctly through all states and is observable via the tree endpoint.

- **Survival across restart with stdout/stderr capture:** run a task that prints identifiable output to both stdout and stderr, wait for completion, kill ashd. Restart ashd. `GET /projects/{id}` — assert the leaf carries `"status": "passed"` with `last_run` populated (task_id, started_at, finished_at, exit_code all present and correct). Verify that the persisted state file retained stdout and stderr contents across restart (read the `ash/` state file directly — stdout and stderr are not part of the tree response). Guards the full serialize→persist→deserialize roundtrip with all ExecutionState fields.

- **Empty state on clean project:** call GET /projects/{id} on a project that has never had a task executed. Assert that no action-plan leaf node has a `status` field in the response. Guards that the state store starts empty and does not inject default status into the tree.

## Key Interfaces / Data Structures

### ExecutionState (asmd in-memory + on-disk record)

```
task_id:     String (UUID v4, from task 01's POST /run response)
status:      "pending" | "running" | "passed" | "failed"
started_at:  Option<DateTime<Utc>>
finished_at: Option<DateTime<Utc>>
exit_code:   Option<i32>
stdout:      Option<String>
stderr:      Option<String>
actor_results: Vec<ActorResult>  // stub for Phase 4; always empty in this task
```

### Persistence format

A flat JSON file written to `ash/` within the project directory. The file is a JSON object keyed by `task_id`, mapping to the serialized ExecutionState record. The filename is deliberately simple — a single flat file, no directory structure. This file is a runtime artifact and must be gitignored (add an entry in `ash/.gitignore`).

### Tree response augmentation

The `GET /projects/{id}` response (defined in Phase 1 / 01) is extended so each action-plan **leaf** node carries optional status metadata alongside its existing `name`/`type` fields:

```jsonc
{
  "name": "01-task.md",
  "type": "file",
  "status": "passed",                    // omitted when no run history; one of: pending | running | passed | failed
  "last_run": {                          // omitted when no run history
    "task_id": "550e8400-...",
    "started_at": "2024-01-01T00:00:00Z",
    "finished_at": "2024-01-01T00:01:00Z",
    "exit_code": 0
  }
}
```

Non-action-plan nodes (Goal, Design, Master plan files, Quality, Actors) are unaffected — they never carry `status` or `last_run`.

## Not in Scope

- **Process spawning and task_id assignment** — creating ash subprocesses, capturing their stdout/stderr pipes, and returning task_id to the caller. Handled by **01** (ashd: POST /run + ash spawning). This task receives a `task_id` from task 01's mechanism and tracks its lifecycle from there.

- **Studio run buttons and tree status icons** — the "▶" button, spinner, ✓/✗ icons, execution banner above markdown, status bar counter. Handled by **03** (studio run buttons + tree status indicators). This task provides the data; task 03 renders it.

- **WebSocket status push patches** — ashd sending `{"op":"replace","path":"/action-plan/.../status","value":"running"}` via `/projects/{id}/ws` so the studio can update in real time. Handled by **04** (execution status in WS patches). This task makes status queryable via REST; it does not push it over WebSocket.

- **Actor results population** — mapping telemetry events (AgentCall, AgentResponse, Error) to structured actor pipeline steps within a task's `actor_results` field. Handled by **Phase 4 / 02** (telemetry WS + per-task pipeline). The `actor_results` array exists as a stub in this task and is always empty.

- **Cancel/query execution control** — modifying running task state via cancel, or querying live process state beyond what the persisted record provides. Deferred per design doc Decision 1a — these use the same `/run` endpoint with different method/payload once the ashd-ash protocol stabilizes.

- **Branch-level status aggregation** — computing `[passed/total]` counts and aggregate icons on directory/branch nodes. This is a pure function on the tree data performed by the studio frontend (task 03); ashd only provides per-leaf status.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- None.

**Specific context:**
- Depends on 01 (task spawning). Testable without studio.
- State file is written to `ash/` directory within the project — gitignored as a runtime artifact.
- Status is embedded in the tree response from `GET /projects/{id}` so the studio doesn't need a separate status endpoint.
- Actor results are a stub for `02-operations`.
