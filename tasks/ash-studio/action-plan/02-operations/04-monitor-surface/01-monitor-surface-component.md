# 01 — Monitor surface component

**Source:** master-plan/02-operations.md — Phase 4: Monitor surface
**Depends on:** Phase 1 / 04 (main content routing), Phase 3 / 01 (POST /projects/{id}/run), Phase 3 / 03 (tree status data on action plan nodes)
**Estimated size:** ~300 LOC

## Goal

Build the monitor surface rendered when an action plan branch node is selected, providing rich execution oversight with summary, task table, and tree navigation.

## Builds

- **Summary bar:** branch name, aggregated counts with icons, "Run all" and "Cancel all" buttons.
- **Task list table:** flat list of descendant leaf tasks. Columns: task name (path relative to branch), status icon, last-run duration, timestamp. Sorted: failed first, then running, then pending, then passed. Click row → navigate tree to task leaf.
- Data sourced from the in-memory tree cache (populated by REST + WS from `01-core`). No new ashd endpoints.

## Tests

- Select branch with mixed-status children → summary shows correct counts, table lists tasks sorted correctly.

## Acceptance Criteria

1. **Monitor surface replaces Phase 1 branch placeholder.** Selecting any action plan branch node (including Action plan root) in the project tree renders the `<MonitorSurface>` component in `MainContent`, replacing the Phase 1 / 04 placeholder text ("Monitor surface — Phase 4"). Non-action-plan nodes (Goal, Design, Master plan, Actors, Quality, file leaves) continue to render their existing views — the monitor surface condition is `selectedNode.type === "container" && selectedNode.path.startsWith("ash/action-plan")`.

2. **Summary bar displays branch name with cascaded aggregated counts.** The summary bar at the top of the monitor surface shows: the branch name (from `selectedNode.name`), aggregated leaf counts grouped by status with icons in the order failed, running, pending, passed (e.g. "1 ✗ failed · 1 ⟳ running · 2 ○ pending · 3 ✓ passed"), a "Run all" button, and a "Cancel all" button. Counts include all descendant leaves recursively — not just direct children.

3. **"Run all" sends sequential POSTs for descendant leaves.** When clicked (and not disabled), iterates all descendant leaf nodes in tree order and sends `POST /projects/{id}/run` with `{ "task_path": "<leaf.path>" }` for each, waiting for each POST to resolve before firing the next (same sequential behavior as the Phase 3 / 03 branch "Run all" button). Disabled (greyed, not clickable) when any descendant leaf has `status: "running"` or `status: "pending"`.

4. **"Cancel all" visibility tied to running state.** Visible only when at least one descendant leaf has `status: "running"` or `status: "pending"`. Hidden (not rendered) otherwise. Sends cancel payloads via `POST /projects/{id}/run` for each running/pending leaf in tree order. The cancel/query mechanism is deferred per tech decision 1a — the `POST /projects/{id}/run` cancel payload format is not yet defined. The button is a no-op stub until cancel is implemented in a later task.

5. **Task list table renders all descendant leaf tasks as flat rows.** Below the summary bar, a table shows one row per descendant leaf. Columns: **Task name** — the path relative to the selected branch (e.g. `01-core/01-task` for a leaf at `ash/action-plan/01-core/01-task.md` when the branch is `ash/action-plan/01-core`), constructed by stripping the branch's path prefix and the `.md` extension; **Status** — the status icon (○ for undefined, ⟳ for pending/running, ✓ for passed, ✗ for failed); **Duration** — computed from `last_run.started_at` to `last_run.finished_at`, formatted as human-readable elapsed time, or "—" when `last_run` is absent; **Timestamp** — formatted from `last_run.finished_at || last_run.started_at`, or "—" when `last_run` is absent.

6. **Table rows sorted: failed, running, pending, passed.** Rows are ordered top-to-bottom: tasks with `status: "failed"` first, then `status: "running"` and `status: "pending"`, then `status: undefined` (never run), then `status: "passed"`. Within each group, rows are sorted alphabetically by task name. The sort is computed as a pure function from tree data — the table re-sorts automatically when a WS "replace" patch changes any descendant's status.

7. **Row click navigates the tree to the leaf.** Clicking a table row calls the `onSelect` callback with the leaf's full `TreeNode.path`. The `MainContent` component (Phase 1 / 04) updates the active selection in the store; `ProjectTree` (Phase 1 / 02) scrolls to the leaf, highlights it, and expands ancestor containers so the leaf is visible. The tree navigation path is unchanged from Phase 1 — this task only adds a new trigger for it (row click).

8. **Table reacts to tree cache changes without polling.** The data displayed in the summary bar and table is a pure computation from the active tab's `treeRoot` in the store. When WS "replace" patches or a reconnect re-fetch update the tree cache, the store snapshot change triggers a re-render that recomputes counts, sorting, and row data. No separate network requests, no polling, no subscriptions beyond the existing store mechanism.

## Unit Tests

- **Summary bar counts with mixed-status branch.** Create a fixture branch node with five descendant leaves: statuses `"passed"`, `"passed"`, `"failed"`, `"running"`, `undefined`. Render `<MonitorSurface selectedNode={branchFixture} />`. Assert the summary bar text contains "2 ✓ passed", "1 ✗ failed", "1 ⟳ running", "1 ○ pending". Guards the recursive descendant count and the four-status cascaded display.

- **Task table sorts failed first, alphabetical within groups.** Create fixture leaves with: `{ name: "02-config", status: "passed" }`, `{ name: "01-init", status: "passed" }`, `{ name: "03-parser", status: "failed" }`, `{ name: "00-setup", status: "failed" }`. Assert the table row order is: "00-setup" (failed), "03-parser" (failed), "01-init" (passed), "02-config" (passed). Guards sort ordering (failed before passed) and alphabetical sub-sort within each group.

- **"Run all" button disabled when a descendant is running; enabled otherwise.** Fixture with 3 leaves — change one to `status: "running"` → assert the "Run all" button has the `disabled` attribute. Change all leaves to `status: "passed"` → assert the button is enabled (no `disabled` attribute). Guards the running-state gating.

- **Row click calls onSelect with the leaf's full path.** Create a branch with a leaf at `path: "ash/action-plan/01-core/01-task.md"`. Render with a mock `onSelect`. Simulate clicking the corresponding table row. Assert `onSelect` was called exactly once with `"ash/action-plan/01-core/01-task.md"`. Guards the tree navigation wiring — the same path that `ProjectTree` uses for selection.

## Key Interfaces / Data Structures

### `<MonitorSurface>` component

Rendered by `<MainContent>` (Phase 1 / 04) when the selected node is an action plan branch container. Follows the prop-driven pattern (tech decision 4): no hooks, no local state — pure function of props.

```tsx
<MonitorSurface
  selectedNode={TreeNode}    // the action plan branch container; type === "container"
  projectPath={string}       // active project's root path for run/cancel POSTs
  onSelect={(path: string) => void}  // navigate the tree to a leaf node
/>
```

The component internally:
- Recursively walks `selectedNode.children` to collect all leaf nodes (type `"file"`, within the action plan subtree)
- Computes aggregated counts from leaf statuses for the summary bar
- Sorts and renders leaf rows for the task table
- Calls existing `POST /projects/{id}/run` for "Run all" and "Cancel all" (the endpoint is built in Phase 3 / 01)

### TreeNode extension (pre-existing, consumed)

The `TreeNode` type already carries `status` and `last_run` fields on action plan nodes (defined in Phase 3 / 03). The monitor surface reads these fields — it does not extend the type:

```
TreeNode = {
  type: "container" | "file"
  name: string
  path: string
  children?: TreeNode[]
  status?: "pending" | "running" | "passed" | "failed"
  last_run?: {
    task_id: string
    started_at: string      // ISO 8601
    finished_at?: string    // ISO 8601; absent while running
    exit_code?: number
  }
}
```

The monitor surface treats `undefined` status as "pending/never run" (○ icon) and `undefined last_run` as "no prior execution" ("—" in duration/timestamp columns).

### Status-to-sort priority

The table sort gives each status an implicit priority:
1. `"failed"` (highest — listed first)
2. `"running"` and `"pending"`
3. `undefined` (pending/never run)
4. `"passed"` (lowest)

Within equal priority, alphabetical by `TreeNode.name`.

## Not in Scope

- **Per-task actor pipeline expandable rows** — the expandable section within each task row showing ordered actor steps (name, agent, status, duration, stdout/stderr toggle). **Phase 4 / 02** (telemetry WS + per-task pipeline). The task rows in this task are flat, non-expandable.

- **Telemetry WebSocket connection** (`/ash/{ash-id}/ws`) — on-demand, per-ash-instance WebSocket for receiving `AgentCall`/`AgentResponse`/`Error` events from ashd. **Phase 4 / 02**. This task operates entirely on the in-memory tree cache; no WebSocket beyond `/projects/{id}/ws` is needed.

- **Filtering controls** on the task table — the master plan lists filtering as a known unknown deferred until telemetry storage and query patterns stabilize. Not in any current task.

- **Historical run browsing** — browsing past execution results beyond the current `last_run`. Deferred per master plan ("Known unknowns: ... historical run browsing — deferred until telemetry storage and query patterns are known").

- **The `POST /projects/{id}/run` endpoint on ashd** — the HTTP handler that spawns ash processes. **Phase 3 / 01** (ashd run endpoint + ash spawning). This task sends POSTs to that endpoint; it does not build or modify it.

- **The cancel payload format for `POST /projects/{id}/run`** — the cancel/query mechanism is deferred per tech decision 1a until the ashd-ash protocol stabilizes. The "Cancel all" button may need to be a stub until a follow-up task defines the cancel payload.

- **Tree-level status indicators and run buttons** — the ○/⟳/✓/✗ icons on tree nodes, "▶" run buttons on leaves, "▶ Run all" on branch nodes in the tree, aggregated `[passed/total]` counts on branch labels. **Phase 3 / 03** (studio run buttons + tree status indicators).

- **Execution banner on task leaf markdown viewer** — the `<ExecutionBanner>` component rendered above `<MarkdownViewer>` when viewing a task leaf with `last_run` data. **Phase 3 / 03**.

- **WS "replace" status patches** — the infrastructure for receiving and applying `{ "op": "replace" }` patches to the in-memory tree. **Phase 3 / 04** (execution status in WS patches). The monitor surface consumes the updated tree data from the store; it does not implement the patch handling.

- **Multi-select checkboxes and bulk action toolbar** — the UI/UX design specifies checkboxes on hover with "Run selected" / "Cancel selected" toolbar. Not covered by any current task (deferred).

- **New ashd endpoints** — data comes entirely from the in-memory tree cache populated by Phase 1 REST and Phase 2/3 WS. No new `GET`/`POST` endpoints are created by this task.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- `01-core/` — static viewer, cooperative editing, and execution infrastructure

**Specific context:**
- The monitor surface renders in the main content area when an action plan branch node is selected.
- Table rows sorted: failed first, then running/pending, then undefined (never run), then passed. Alphabetical within each group.
- Tree navigation on row click reuses the existing tree routing from Phase 1.
