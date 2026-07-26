# 04 — Studio: execution status in WS patches

**Source:** master-plan/01-core.md — Phase 3: Execution
**Depends on:** Phase 2 / 03, 02, 03
**Estimated size:** ~150 LOC

## Goal

Extend the Phase 2 WebSocket infrastructure to carry execution status updates.

## Builds

- ashd includes execution status changes in JSON patches via `/projects/{id}/ws` (built in Phase 2 / 01). Patch format: `{ op: "replace", path: "/action-plan/.../status", value: "running" }`.
- Studio applies status patches to the in-memory tree cache, triggers re-render of affected tree nodes and execution banner if task is being viewed.
- Aggregate counts recompute as a pure function on tree data — no additional WS messages needed.

## Acceptance Criteria

1. **ashd emits WS status patches on execution state transitions.** When a task's status changes in the Phase 3 / 02 persistence layer (e.g., `pending` → `running`, `running` → `passed`), ashd broadcasts a JSON text frame on all `/projects/{id}/ws` connections with `"op": "replace"`, a JSON Pointer `"path"` identifying the leaf node (e.g., `"/action-plan/01-core/03-execution/01-task/status"`), and `"value"` set to the new status string (`"pending"`, `"running"`, `"passed"`, or `"failed"`). The patch is broadcast alongside existing `"op": "update"` file-change patches — the same socket carries both, distinguished by the `"op"` field. Observable: connect a WS client tool (e.g., `websocat`), POST a run to the project, and observe `{ "op": "replace", "path": "/action-plan/.../status", "value": "running" }` arrive as a text frame within the same socket that also delivers file-change patches.

2. **Studio WS handler routes `"replace"` patches to the tree cache.** The JS store receives an `"op": "replace"` WS message from the tab's `/projects/{id}/ws` socket (the handler from Phase 2 / 03 is extended to recognize `"replace"` in addition to `"update"`). It updates the TreeNode identified by the patch's JSON Pointer `path` — setting `node.status` to the patch's `value`. The full store snapshot is emitted, triggering the root-level `useEffect` re-render (per tech decision 4). The content cache (`contentCache[key]`) is **not** touched by `"replace"` patches. Observable: send a mock `"replace"` patch to the WS handler (e.g., via a test fixture or manually-triggered WS mock) and verify the tree store's TreeNode for that path has `status` updated.

3. **Tree node status icons re-render on tree cache change.** When the store snapshot changes because of a `"replace"` patch, the `<ProjectTree>` component re-renders via props. The status icons rendered by Phase 3 / 03 (○ pending, ⟳ running, ✓ passed, ✗ failed) reflect the new `node.status` value from the updated tree cache. Observable: after a mock `"replace"` patch changes a leaf `status` from `undefined` to `"running"`, the tree renders the ⟳ icon for that node — no manual page interaction required.

4. **Branch aggregate counts and icons recompute on descendant status change.** When a leaf node's `status` is updated via a `"replace"` patch, all ancestor branch nodes' `[passed/total]` counts and aggregate icons (worst-status indicator) recompute. This is automatic because Phase 3 / 03 already implements the aggregate function as a pure computation on the tree data — the store snapshot change triggers a fresh render which feeds the updated tree to the existing aggregate logic. No additional WS messages are emitted for branches. Observable: a fixture branch with 4 leaves, one `"running"` — send a `"replace"` patch marking it `"passed"`. The branch count transitions from `[0/4]` (while running doesn't count as passed) to `[1/4]` and the aggregate icon switches from ⟳ to ✗ (if another leaf is failed) or ✓ (if all others passed).

5. **Execution banner updates when a `"replace"` patch affects the viewed leaf.** When the store snapshot changes and the affected leaf node's path matches the currently selected node (the leaf whose markdown is displayed in the main content panel), the `<ExecutionBanner>` component re-renders. It reads the updated `node.status` from the new store snapshot. `node.last_run` data (task_id, started_at, finished_at, exit_code) is sourced from the initial tree load and the reconnect re-fetch path (Phase 2 / 03) — the `"replace"` patch does not carry `last_run` fields. Observable: select a running task leaf in the tree (its markdown is shown with the execution banner visible), then send a `"replace"` patch marking it `"failed"`. The banner transitions from showing the spinner status to showing a ✗ with exit code (from the existing `last_run` in the store) — no navigation away and back required. [CONFLICT: Phase 3 / 02] `stderr` is not present in the tree response — the failed-task banner cannot display stderr until task 02 is updated to include it, or a separate per-task stderr endpoint is added.

6. **Only action-plan nodes are affected.** `"replace"` patches have paths that always start with `"/action-plan/"` — they reference action-plan leaf nodes only. Non-action-plan nodes (Goal, Design, Master plan files, Actors, Quality) never receive status patches and the tree store update logic ignores paths with non-action-plan prefixes (or those nodes simply don't have a `status` field to update). The existing `"update"` patches for file changes are unaffected by this task — they continue to work exactly as Phase 2 / 03 left them.

## Unit Tests

- **`"replace"` patch → tree node `status` updated in store, tree re-renders.** Mock the WS socket to deliver a JSON text frame `{ "op": "replace", "path": "/action-plan/01-core/01-task/status", "value": "running" }`. The store holds a TreeNode at that path with `status: undefined`. After processing, assert `store.state.treeRoot` has `status: "running"` on that leaf. Assert the `<ProjectTree>` component has re-rendered and the corresponding DOM node now shows the ⟳ icon. Guards the new patch op routing from socket → store → tree DOM, ensuring `"replace"` patches don't interfere with the existing `"update"` (file content) patch path.

- **`"replace"` patch triggers branch aggregate recomputation.** Set the store with a branch tree: a directory node containing three leaf children — statuses `"passed"`, `"running"`, `undefined`. The tree renders `[1/3]` with ⟳ aggregate icon. Send a WS `"replace"` patch changing the `"running"` leaf to `"failed"`. Assert the branch node DOM now shows `[1/3]` (passed count unchanged) and the aggregate icon becomes ✗ (failed overrides pending). Guards that store update → aggregate recompute is a single render cycle with no delay or extra message.

- **`"replace"` patch on viewed leaf updates execution banner.** Set the store's selected node to a leaf with `status: "running"` and `last_run: { task_id: "t1", started_at: "2024-01-01T00:00:00Z", finished_at: "2024-01-01T00:01:00Z", exit_code: 1 }` (pre-populated, as after a reconnect re-fetch). The `<ExecutionBanner>` in the main content panel shows a ⟳ spinner (because `status` is `"running"`). Send a WS `"replace"` patch `{ "op": "replace", "path": "/action-plan/01-core/01-task/status", "value": "failed" }`. Assert the banner DOM now shows ✗ and exit code 1 — the status icon and text derive from the updated `node.status`, while the exit code comes from the pre-existing `node.last_run`. Guards that the banner re-renders on status change in the store snapshot and that the path-match check works correctly. [CONFLICT: Phase 3 / 02] The `stderr` field is not present in the tree response — the `<pre>` block for stderr cannot be tested until task 02 is updated or a separate stderr-fetch mechanism is added.

- **File-content `"update"` patches are unaffected.** Verify that an existing `{ "op": "update", "path": ".ash/goal/01-vision.md", "value": "new content" }` patch still routes through the content cache path and re-renders the markdown viewer — exactly as it did before. The `"replace"` handler added by this task must not intercept or alter `"update"` message processing. Guards that the op routing (`"replace"` ↔ `"update"`) is an additive change that doesn't regress Phase 2.

## Key Interfaces / Data Structures

### WS message shape extension (extending Phase 2 / 01)

The `/projects/{id}/ws` socket now carries two op types. The existing `"update"` op is unchanged. The new `"replace"` op is defined here:

```json
{
  "op": "replace",
  "path": "/action-plan/01-core/03-execution/01-task/status",
  "value": "running"
}
```

- `"op"` — `"replace"` for tree-node status updates (distinct from `"update"` for file content).
- `"path"` — JSON Pointer (RFC 6901) into the action-plan sub-tree. Segments match the directory/file hierarchy under `.ash/action-plan/`, anchored from the project root's "action-plan" container. The final segment is `"status"` — always ends in `/status` since only status fields are patched.
- `"value"` — one of `"pending"`, `"running"`, `"passed"`, or `"failed"`. Matches the `status` field on the `TreeNode` type defined in Phase 3 / 03.

The JSON Pointer path uses segments that match `TreeNode.name` — since children are a `TreeNode[]` array (per Phase 1 / 01 and Phase 1 / 02), the walk iterates at each level to find the child whose `name` matches the current segment. File `name`s are sans-extension per Phase 1 / 02 (e.g., `"01-task"` not `"01-task.md"`), so the JSON Pointer segment for a leaf is the file stem.

### Studio WS handler extension (extending Phase 2 / 03)

The WS message handler from Phase 2 / 03 is extended to route on `message.op`:

- `"update"` — unchanged. Updates `contentCache`, re-renders affected sections per Phase 2 / 03 behavior.
- `"replace"` — new. Walks the tree rooted at `treeRoot` by `message.path` segments (stripping trailing `"/status"`), sets `node.status = message.value`, emits the store snapshot. Does not touch `contentCache`.

The two ops are fully independent — additive, not regressive. `"replace"` and `"update"` patches share the same `/projects/{id}/ws` socket; the `"op"` field in each WS text frame determines routing.

### JSON Pointer path → TreeNode resolution

The `"replace"` patch path `"/action-plan/01-core/01-task/status"` resolves to a TreeNode by stripping the trailing `"/status"` segment and walking the remaining segments through the children arrays, matching `node.name` at each level:

```
Segments: ["action-plan", "01-core", "01-task"]
Walk:     root.children.find(c => c.name === "action-plan")
              .children.find(c => c.name === "01-core")
              .children.find(c => c.name === "01-task")
```

The name-matching convention follows Phase 1 / 02: file `name`s are sans-extension (e.g., `"01-task"` not `"01-task.md"`), and container `name`s are the directory name (e.g., `"01-core"`).

## Not in Scope

- **ashd execution state transitions and persistence** — the lifecycle from `pending` → `running` → `passed`/`failed`, writing state to disk, and serving status via `GET /projects/{id}` REST responses. **Phase 3 / 02** (ashd execution state persistence). This task only emits and consumes WS patches for state transitions that task 02 already manages.

- **Studio run buttons, status icons, aggregate counts, and execution banner rendering** — the "▶" button, spinner/✓/✗ icons, `[passed/total]` branch counts, and `<ExecutionBanner>` component. **Phase 3 / 03** (studio run buttons + tree status indicators). This task makes that UI live by feeding it real-time status data via the tree cache; it does not build or modify the visual components.

- **The base `/projects/{id}/ws` endpoint, filesystem watching, and file-change patch broadcast** — the WS server, inotify watcher, and `{ "op": "update" }` patch construction. **Phase 2 / 01** (ashd file watch + WS tree updates). This task adds a new patch type to the existing broadcast infrastructure; it does not build the infrastructure.

- **Studio WS connection management, file-content patch handling, and reconnect logic** — opening/closing per-tab sockets, applying `"update"` patches to the content cache, section-level re-render, "Working..." state clearing, and disconnect → full-tree-refetch on reconnect. **Phase 2 / 03** (studio WS integration + live refresh). This task extends the WS handler within the connection management built by task Phase 2 / 03.

- **The monitor surface** — the dedicated branch-monitoring panel with summary bar, task list table, sortable rows, and per-task pipeline expandable rows. **Phase 4 / 01** (monitor surface component). The tree-level status updates here are the data foundation for the monitor surface, but the surface itself is separate.

- **Per-ash-instance telemetry WebSocket** (`/ash/{ash-id}/ws`) — the raw telemtry forwarding channel for per-task actor pipeline details. **Phase 4 / 02** (telemetry WS + per-task pipeline). This task operates on the project-scoped tree-update socket; the ash-instance telemetry socket is a separate endpoint.

- **`last_run` metadata propagation via WS** — the `last_run` object (task_id, started_at, finished_at, exit_code) on TreeNode. The `"replace"` patch carries only the `status` field change. `last_run` metadata enters the store via the initial tree load (`GET /projects/{id}` REST response, which includes `status` and `last_run` per Phase 3 / 02) and via the reconnect re-fetch path in Phase 2 / 03. There is no live-push mechanism for `last_run` updates — only `status` changes are pushed via `"replace"` patches. [CONFLICT: Phase 3 / 02] `stderr` is explicitly excluded from the tree response (task 02 line 38: "stdout and stderr are not part of the tree response"). The studio has no mechanism to display stderr for failed tasks until task 02 is updated or a separate stderr endpoint is added.

- **Cancel/query execution control** — modifying running task state. Deferred per tech decision 1a until the ashd-ash protocol stabilizes.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- None.

**Specific context:**
- Depends on Phase 2 / 03 (WS infrastructure in studio), 02 (ashd execution state), 03 (status UI).
- JSON patch format: `{ op: "replace", path: "/action-plan/.../status", value: "running" }` — uses JSON Pointer paths within the tree structure.
- Aggregate counts are computed as a pure function on tree data — no new WS messages needed for branch updates.
- Patch format was defined as infrastructure in Phase 2 / 01; this task adds the execution-specific patch handling.
