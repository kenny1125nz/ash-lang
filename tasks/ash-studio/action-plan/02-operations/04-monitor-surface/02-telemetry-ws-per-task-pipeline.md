# 02 — Telemetry WS + per-task pipeline

**Source:** master-plan/02-operations.md — Phase 4: Monitor surface
**Depends on:** Phase 3 / 01 (task_id from POST /run), Phase 3 / 04 (status "replace" patches on project tree WS), Phase 4 / 01 (monitor surface task table)
**Estimated size:** ~250 LOC

## Goal

Add an on-demand telemetry WebSocket connection and per-task actor pipeline view within the monitor surface.

## Builds

- **Telemetry WS connection:** connect to `/ash/{ash-id}/ws` when user expands per-task pipeline. ash-id from the run response (Phase 3 / 01). Disconnect on collapse or task completion.
- **Event parsing:** receive AgentCall/AgentResponse/Error events via ashd-ash protocol (ashd forwards without transformation). Parse into actor pipeline steps with name, agent, status, duration.
- **Per-task pipeline view:** expandable row showing ordered actor steps. Completed steps: stdout/stderr toggle. Failed steps: highlighted, stderr shown by default.

## Tests

- Run task with actors → expand pipeline → events received, steps rendered.
- Failed actor → stderr expanded.
- Collapse → WS disconnected.

## Acceptance Criteria

1. **Per-task WebSocket connects on expand.** When a user clicks the expand toggle on a task row in the monitor surface table, the studio opens a WebSocket to `/ash/{ash-id}/ws` where `ash-id` is the `task_id` returned by `POST /projects/{id}/run` (Phase 3 / 01) and stored in the `TreeNode.last_run.task_id` of that task leaf. The socket opens only if the task's `status` is `"running"` — expanding a completed or never-run task row does not open a socket. Connection uses the same base URL as the project tree WS (`/projects/{id}/ws` from Phase 2 / 03), swapping the path. The socket is held per-task: expanding two different running tasks opens two independent sockets; collapsing one disconnects only its socket.

2. **WebSocket disconnects on collapse or task completion.** Collapsing the expanded task row closes the socket. Re-expanding (if the task is still running) reopens a fresh socket — no reconnect state is preserved. Additionally, when the task's `status` transitions from `"running"` to `"passed"` or `"failed"` (observed via the existing `"replace"` patch on `/projects/{id}/ws` from Phase 3 / 04), the socket is closed. The pipeline view remains rendered with the accumulated steps — the WebSocket lifecycle is purely about receiving live events; the pipeline data persists in component state after the socket closes.

3. **AgentCall events create pending pipeline steps.** When the telemetry WebSocket delivers a text frame, the message is parsed as an ashd-ash `TEL:{json}` frame — the `TEL:` prefix is stripped, the remainder is parsed as JSON. If the JSON has `kind: "AgentCall"`, a new pipeline step is added with status `"running"` using fields from the payload: `actor` (step name), `agent`, the event's `timestamp` as the start time. If a `TEL:` frame arrives that is not valid JSON, it is silently dropped. Non-`TEL:` frames (e.g., status frames) are ignored.

4. **AgentResponse events complete pipeline steps.** When a `TEL:{json}` frame with `kind: "AgentResponse"` arrives, the pipeline step matching the same `actor` name transitions to `status: "passed"`. The step's duration is computed as `payload.duration_ms` (the round-trip time reported by the pipeline executor), not as wall-clock difference between AgentCall and AgentResponse timestamps. The step accumulates `stdout` and `stderr` from the payload — both are optional strings that may be truncated. If an AgentResponse arrives for an `actor` with no corresponding AgentCall step (e.g., the socket connected mid-execution), a step is created with `status: "passed"` and whatever payload fields are available — the AgentCall may have been missed but the result still renders.

5. **Error events mark steps as failed.** When a `TEL:{json}` frame with `kind: "Error"` arrives — with `source: "actor_pipeline"` — the pipeline step matching the `actor` name from the payload transitions to `status: "failed"`. The step's `stderr` is set from the payload. If an Error arrives for an `actor` with no prior AgentCall step, a step is created with `status: "failed"` and stderr populated. Failed steps are visually highlighted in the pipeline view with a red border or background tint; their stderr toggle is **expanded by default** (collapsed by default for passed steps).

6. **Pipeline view renders ordered actor steps with stdout/stderr toggles.** Within the expandable task row, the pipeline view renders one line per actor step in insertion order (matching the order events were received). Each step shows: the `actor` name, the `agent` (e.g., `"echo"`), a status icon (✓ for passed, ✗ for failed, ⟳ for running), and duration (formatted as e.g. "2.3s" or "—" while running). Steps with `stdout` or `stderr` present render a clickable toggle button — "stdout" and "stderr" as separate toggles side by side. Clicking a toggle shows the corresponding text in a monospace `<pre>` block below the step line. Only one output block (stdout or stderr) is visible at a time per step — clicking one toggle hides the other. For failed steps, the stderr block is expanded by default on render.

7. **No socket → tree cache route.** Telemetry events from `/ash/{ash-id}/ws` do **not** update the tree cache or the project tree WS' `"replace"` patches. The pipeline view manages its own local step list derived from parsed `TEL:` frames. The `task_id` → `status` mapping in the tree (Phase 3 / 03 and Phase 3 / 04) and the pipeline actor-level events are independent data flows — they converge in the monitor surface UI only (a running task shows both a ⟳ status icon in the table row and a live pipeline view when expanded).

## Unit Tests

- **AgentCall → AgentResponse pipeline step with duration.** Mock the WS socket to deliver two text frames in sequence: `TEL:{"kind":"AgentCall","actor":"assess","agent":"echo","timestamp":1719000000000,"payload":{}}}` then `TEL:{"kind":"AgentResponse","actor":"assess","agent":"echo","duration_ms":2300,"exit_code":0,"stdout":"OK","payload":{}}}}`. Assert the `<PipelineView>` renders one step named "assess" with agent "echo", status ✓, computed duration "2.3s", and a stdout toggle available. Guards the basic event pairing and the use of `payload.duration_ms` for timing (not wall-clock diff).

- **Error event on a running step defaults stderr expanded.** Mock the WS with: `TEL:{"kind":"AgentCall","actor":"planner","agent":"o1","timestamp":1719000001000,"payload":{}}}}` followed by `TEL:{"kind":"Error","source":"actor_pipeline","actor":"planner","agent":"o1","stderr":"RuntimeError: ...\n  at line 42","exit_code":1,"payload":{}}}}`. Assert the step shows status ✗, the stderr toggle is expanded by default, and the `<pre>` block contains "RuntimeError: ...". Guards the failure path: error marking, default-expanded stderr, and the `source: "actor_pipeline"` filter (non-pipeline Error events should not create steps).

- **Collapse disconnects WS and preserves accumulated steps.** Prime the component with two pipeline steps (one passed, one running) from previously received events, with the WebSocket connected (`ws.readyState === WebSocket.OPEN`). Collapse the row. Assert `ws.close()` was called. Re-expand the row (task is still `status: "running"`). Assert a new WebSocket was created (the previous socket is not reused) and the two previously accumulated pipeline steps are still rendered — collapse does not clear the step list; only component unmount does.

## Key Interfaces / Data Structures

### Telemetry WebSocket endpoint

```
/ash/{ash-id}/ws   →  WebSocket: raw telemetry forward from ashd to studio
```

- **URL construction:** same origin as the project tree WS (`/projects/{id}/ws` from Phase 2 / 03). The `ash-id` is the `task_id` from the run response (`TreeNode.last_run.task_id`), a UUID v4 string.
- **Frame format:** ashd-ash wire protocol. Text frames have the format `VERB:BODY`. The studio parses `TEL:` frames only — the body is JSON matching the `TelemetryEvent` structure from `ash/src/telemetry/event.rs:50-83`. All other frame verbs (`STA:`, `ABT:`, etc.) are ignored.
- **No replay, no handshake.** If the socket disconnects for any reason other than collapse or task completion, no auto-reconnect occurs. The accumulated pipeline steps remain displayed. Re-expanding creates a fresh socket.
- **Origin scoping (implied by tab isolation, tech decision 8).** Each tab that has an expanded running task creates its own `/ash/{ash-id}/ws` socket. Multiple expanded rows in the same tab create multiple sockets, each targeting a different `ash-id`.

### Telemetry event shapes (received over `/ash/{ash-id}/ws`)

The body of `TEL:` frames maps to `TelemetryEvent` (`ash/src/telemetry/event.rs:50-83`). The studio only cares about `kind` and relevant payload fields:

```jsonc
// AgentCall — actor step started
{
  "kind": "AgentCall",
  "timestamp": 1719000000000,         // unix millis
  "payload": {
    "actor": "assess",                 // step name
    "agent": "echo",                  // agent identifier (e.g. "echo:gpt-4")
    "model": "gpt-4",                 // model (optional)
    "leaf": ".ash/action-plan/01-core/01-task.md"  // the task file path
  }
}

// AgentResponse — actor step completed
{
  "kind": "AgentResponse",
  "timestamp": 1719000002300,
  "payload": {
    "actor": "assess",
    "agent": "echo",
    "duration_ms": 2300,              // round-trip time from pipeline executor
    "exit_code": 0,
    "stdout": "OK",                   // optional string, may be truncated
    "stderr": null,                   // optional string, may be truncated
    "leaf": ".ash/action-plan/01-core/01-task.md"
  }
}

// Error — actor step failed
{
  "kind": "Error",
  "timestamp": 1719000002400,
  "payload": {
    "source": "actor_pipeline",       // required — only "actor_pipeline" errors create pipeline steps
    "actor": "planner",
    "agent": "o1",
    "exit_code": 1,
    "stderr": "RuntimeError: ...",
    "leaf": ".ash/action-plan/01-core/01-task.md"
  }
}
```

The payload shapes are defined by the pipeline executor task (`tasks/ash-actors/04-pipeline-executor.md:42-64`). For now the studio parses these fields optimistically — any extra fields in the payload are ignored, and missing optional fields (e.g. `stdout` absent on AgentResponse) are treated as absent (no toggle button rendered).

### `PipelineStep` data structure (studio-side)

Accumulated per-task, persisted in component state during the row's lifecycle. Cleared when the component unmounts (the task row component's lifetime ends — e.g., the user navigates to a different branch, collapsing the expandable section and removing it from the DOM).

```ts
interface PipelineStep {
  actor: string;              // step name, from payload.actor
  agent: string;              // from payload.agent
  status: "running" | "passed" | "failed";
  durationMs?: number;        // from AgentResponse.payload.duration_ms; absent while running
  stdout?: string;             // from AgentResponse.payload.stdout; absent if no output
  stderr?: string;             // from AgentResponse or Error payload.stderr; absent if no output
}
```

### `<PipelineView>` component

Rendered inside the expandable section of a task row. Follows the prop-driven pattern (tech decision 4): no hooks for state management — the component is a pure function of props, with the WS lifecycle managed one level up.

```tsx
<PipelineView
  taskId={string}              // ash-id (task_id) for WS URL construction
  isRunning={boolean}          // true while tree node status === "running"; gates WS connection
  onCloseSocket={(closeFn: () => void) => void}  // the parent registers a close callback
/>
```

The parent (the task row component) manages the WebSocket lifecycle — opening and closing the socket in response to `isRunning` and expand/collapse state changes. `<PipelineView>` renders only: it receives `steps: PipelineStep[]` and toggle callbacks as props. The pipeline step data (`PipelineStep[]`) is held in the parent row component's state — the row persists its pipeline steps for its lifetime (expand → collapse → re-expand), only clearing on unmount.

### Integration point with Phase 4 / 01 task rows

[GAP: Phase 4 / 01] Phase 4 / 01 builds a flat, non-expandable task table. This task is therefore responsible for adding the expand/unexpand toggle and the expandable section to each task row, in addition to the pipeline content inside it. The row component (built or extended here) is responsible for:

1. Reading `TreeNode.last_run.task_id` to construct the WS URL
2. Opening the socket when `expanded === true && node.status === "running"`
3. Closing the socket when `expanded === false` or `node.status` transitions to `"passed"`/`"failed"`
4. Parsing `TEL:` frames and updating `PipelineStep[]` state
5. Passing the accumulated `PipelineStep[]` as props to `<PipelineView>`

## Not in Scope

- **The monitor surface task list table** — the flat table of descendant leaf tasks with sortable rows, summary bar, "Run all" and "Cancel all" buttons. **Phase 4 / 01** (monitor surface component). This task adds expand/unexpand toggles to those rows and builds the pipeline content inside the expandable section; the flat table and its row data are already provided by 01.

- **ashd-side telemetry forwarding from ash CLI to `/ash/{ash-id}/ws`** — ashd receiving `TEL:` frames from ash over the low-level ash WebSocket protocol and forwarding them to the studio-facing `/ash/{ash-id}/ws` endpoint. [GAP] No prior task builds the `/ash/{ash-id}/ws` WebSocket endpoint on ashd. Phase 3 / 01 handles ash process spawning but does not build telemetry endpoints. The implementing agent must add the `/ash/{ash-id}/ws` endpoint on ashd as part of this task or coordinate a separate ashd-side task. The existing `WsServer` (`ashd/src/ws.rs`) and `FrameRouter` (`ashd/src/router.rs`) may provide reusable infrastructure.

- **The `POST /projects/{id}/run` endpoint that returns `task_id`** — the HTTP handler that spawns ash and returns the `ash-id` consumed by this task's WebSocket URL. **Phase 3 / 01**.

- **Status patches on the project tree WS (`/projects/{id}/ws`)** — the `{ "op": "replace" }` patches that carry `status` transitions from `"running"` → `"passed"`/`"failed"`. **Phase 3 / 04** (execution status in WS patches). This task consumes those patches only to detect when to close the telemetry socket on task completion — it does not emit or modify them.

- **Tree-level status indicators, run buttons, aggregate counts, and execution banner** — the ○/⟳/✓/✗ icons, "▶" buttons, `[passed/total]` counts, and `<ExecutionBanner>` on task leaf markdown views. **Phase 3 / 03** (studio run buttons + tree status indicators).

- **Pipeline executor telemetry payload spec** — the `AgentCall`/`AgentResponse`/`Error` payload shapes emitted by the ash actor pipeline. Defined in `tasks/ash-actors/04-pipeline-executor.md` and `ash/src/telemetry/event.rs`. This task consumes those shapes; it does not define or implement them. If the payload format changes later, only the event parsing logic in this task needs updating.

- **Actor management, actor sets, or actor assignment** — the Actors tree node, actor editing panel, assignment UI, and per-container overrides. **Phase 5** (actor management).

- **Historical run browsing** — viewing pipeline steps from past runs. The pipeline data is ephemeral (component state, cleared on unmount). Historical pipeline replay is a separate concern deferred until telemetry storage patterns are known (see master plan known unknowns).

- **Filtering controls on the pipeline view** — filtering actor steps by status or agent within the expanded pipeline. Deferred per master plan.

- **Auto-reconnect on socket disconnect** — if the telemetry socket drops for reasons other than collapse or completion (network blip, ashd restart), no reconnect is attempted. The accumulated steps remain displayed. The user must collapse and re-expand to reconnect.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- `01-core/` — static viewer, cooperative editing, and execution infrastructure

**Specific context:**
- The ashd-ash protocol is defined in Phase 3 (Phase 3 / 01 — ashd run endpoint + ash spawning).
- ashd forwards AgentCall/AgentResponse/Error events without transformation to the studio WebSocket.
- The pipeline view lives inside the task list table rows from Phase 4 / 01, as expandable sections added by this task.
