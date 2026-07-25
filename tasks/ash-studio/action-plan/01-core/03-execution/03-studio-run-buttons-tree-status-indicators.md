# 03 — Studio: run buttons + tree status indicators

**Source:** master-plan/01-core.md — Phase 3: Execution
**Depends on:** Phase 1 / 02, Phase 1 / 04
**Estimated size:** ~250 LOC

## Goal

Add execution controls and live status to the project tree and markdown viewer.

## Builds

- **Run button (leaf nodes):** "▶" button on each action plan leaf. Click → `POST /projects/{id}/run`. Disabled while running (spinner replaces icon).
- **Run all button (branch nodes):** "▶ Run all" on action plan branches. Triggers sequential POSTs for descendant leaves. Disabled while any child runs.
- **Status icons:** leaf nodes — pending ○, running ⟳, passed ✓, failed ✗. Updated via WS tree patches (Phase 2 WS extended in 04).
- **Aggregated counts:** branch nodes `[passed/total]`, aggregate icon reflects worst descendant status.
- **Execution banner:** appears above markdown when viewing a leaf that ran. Shows status, duration, exit code. Failed tasks show stderr summary.
- **Status bar:** running-operations counter — "2 tasks running" / "idle".

## Acceptance Criteria

1. **Run button on leaf nodes.** Every action plan leaf node in the project tree renders a "▶" button to its right. Clicking it sends `POST /projects/{id}/run` with payload `{ "task_path": "<node.path>" }` to ashd. While the POST is in flight, the button is replaced by an animated spinner (⟳). On successful POST response (`{ ok: true, data: { task_id } }`), the spinner continues and the node's status icon shows running (⟳). On POST error, the button reappears enabled (with the previous status intact) and the error is surfaced in the status bar.

2. **Run all button on branch nodes.** Every action plan branch (container) node renders a "▶ Run all" button to its right. Clicking it iterates over all descendant leaf nodes (depth-first, in tree order) and sends sequential `POST /projects/{id}/run` for each — the next POST fires only after the previous one resolves. The button is disabled (greyed out, not clickable) while any descendant leaf has `status: "running"`. A branch with zero leaf descendants (empty container) still shows the button but it is disabled with no effect on click.

3. **Status icons on leaf nodes.** Each action plan leaf renders a status icon to the left of its label, based on the node's `status` field from the tree JSON: ○ for `undefined`/no status (pending/never run), ⟳ for `"pending"` (between POST and ash spawning), ⟳ (animated spinner) for `"running"`, ✓ for `"passed"`, ✗ for `"failed"`. The icon is absent for non-action-plan nodes (Goal, Design, Master plan files, Actors, Quality) — those nodes are untouched.

4. **Aggregated counts and icons on branch nodes.** Each action plan branch node renders `[passed/total]` to the right of its label, where `passed` is the count of descendant leaf nodes with `status: "passed"` and `total` is the count of all descendant leaves. The aggregate icon to the left of the count reflects the worst descendant status: ⟳ (spinner) if any descendant is `"running"`, ✗ if any is `"failed"` and none are `"running"`, ✓ if all are `"passed"`, ○ if all are `undefined` or `"pending"`. The icon and count update as descendants change — computed as a pure function from the tree data; no additional server messages are needed.

5. **Execution banner on leaf view.** When the main content panel is viewing an action plan leaf that carries `last_run` data in its TreeNode, an `<ExecutionBanner>` component renders above the markdown content. It shows: the status icon (same icons as the tree), the duration computed from `started_at` to `finished_at` (or "in progress" if `finished_at` is absent), and the exit code if `finished_at` is present. For `status: "failed"`, the `stderr` from `last_run` is displayed in a monospace `<pre>` block below the banner summary. The banner is hidden when `last_run` is absent (never-run task). Selecting a different node clears the banner.

6. **Status bar running-operations counter.** The status bar's right side replaces the Phase 1 "0 running" stub with a live counter computed from the active project's tree data: counts all descendant leaf nodes with `status: "running"` and displays "N task(s) running" (plural-aware), or "idle" when the count is 0. This counter spans all action-plan leaves in the project, not just the selected branch's subtree. It updates whenever the store snapshot changes.

## Unit Tests

- **Run button sends correct POST and transitions UI.** Mock the fetch layer to return `{ ok: true, data: { task_id: "t1" } }`. Render a leaf node with `path: "ash/action-plan/01-task.md"` and `status: undefined`. Assert the "▶" button is present. Simulate click. Assert one fetch call to `/projects/{id}/run` with body `{ task_path: "ash/action-plan/01-task.md" }`. Assert the button is replaced by a spinner and the node's `status` transitions to `"running"` in the store. Then mock the fetch layer to reject. Render a similar leaf, click. Assert the button reappears (enabled) and the tree's status bar shows the error message. Guards the full happy-path and error-recovery UI transitions.

- **Branch aggregate recomputes correctly for mixed descendants.** Create a fixture branch node with four leaf children: statuses `"passed"`, `"running"`, `"failed"`, `undefined` (pending). Assert the branch renders `[1/4]` with a spinner icon (running is the worst status). Remove the `"running"` child from the fixture (simulating a tree patch that updates the branch). Assert the branch now renders `[1/3]` with a red ✗ icon (failed is now the worst). Remove the `"failed"` child. Assert `[1/2]` with ✓ (all passed). Replace all remaining with `undefined`. Assert `[0/1]` with ○ (all pending). Guards the worst-status priority (running > failed > passed > pending) and count recomputation as tree data changes.

- **Status bar counter reflects all running tasks across the project.** Prime the store with a tree root whose action plan subtree contains 2 leaves with `status: "running"`, 3 with `"passed"`, and 1 with `"failed"`. Assert the `<StatusBar>` renders `"2 tasks running"`. Update the store to change both running leaves to `"passed"`. Assert the status bar renders `"idle"`. Guards the across-tree count (not scoped to selected node) and the idle transition.

- **Execution banner on failed task shows stderr.** Render a leaf node viewer with `last_run: { task_id: "t1", status: "failed", started_at: "2024-01-01T00:00:00Z", finished_at: "2024-01-01T00:00:03Z", exit_code: 1, stderr: "Error: something went wrong\n  at line 42" }`. Assert the `<ExecutionBanner>` renders with a ✗ icon, shows the computed duration (3 seconds), shows exit code 1, and displays the stderr string in a monospace block above the markdown content. Select a different file node with no `last_run`. Assert the banner is not present. Guards the failed-task path (stderr visibility) and the absent-execution path (banner hidden).

## Key Interfaces / Data Structures

### TreeNode extension

The Phase 1 / 02 `TreeNode` type is extended to carry optional execution metadata on action-plan nodes. The existing `type`, `name`, `path`, `children` fields are unchanged:

```
TreeNode = {
  type: "container" | "file"
  name: string
  path: string
  children?: TreeNode[]
  // Added by Phase 3 — present only on action-plan nodes:
  status?: "pending" | "running" | "passed" | "failed"
  last_run?: {
    task_id: string
    started_at: string     // ISO 8601
    finished_at?: string   // ISO 8601; absent while running
    exit_code?: number     // absent while running
    stderr?: string        // first N lines, truncated by ashd (task 02); absent on passed
  }
}
```

Non-action-plan nodes (Goal, Design, Master plan files, Actors, Quality) never carry `status` or `last_run`. The absence of these fields is the signal that no execution state exists — the tree and banner must treat `undefined` as "never run, no icon needed."

> [CONFLICT: Phase 3 / 02] `last_run.stderr` — task 02 (execution state persistence) states "stdout and stderr are not part of the tree response" (line 38). The tree response `last_run` object from ashd will **not** carry `stderr`. The studio needs a separate mechanism to fetch stderr for failed-task banners (e.g., a per-task stderr endpoint, or task 02 must be updated to include stderr in the tree response).

### `<ExecutionBanner>` component

Rendered above `<MarkdownViewer>` in the main content panel when the selected node has `last_run` data:

```tsx
<ExecutionBanner
  status={"pending" | "running" | "passed" | "failed"}
  exitCode={number | null}
  duration={number | null}    // ms, computed from started_at → finished_at; null if still running
  stderr={string | null}      // shown only if status === "failed"; [CONFLICT: Phase 3 / 02] — not present in tree response, needs alternate fetching
/>
```

Hidden (renders `null`) when the selected node has no `last_run`. Calling code in `<MainContent>` (Phase 1 / 04) is responsible for checking `selectedNode.last_run` and conditionally rendering this banner before the markdown viewer.

### API call for run (consuming Phase 3 / 01)

```
POST /projects/{id}/run
Content-Type: application/json

Request:  { "task_path": "ash/action-plan/01-core/01-task.md" }
Response: { "ok": true, "data": { "task_id": "550e8400-..." } }
          { "ok": false, "error": "<message>" }
```

The studio sends exactly `task_path` — the path from the `TreeNode.path` field. Agent/model overrides and actor sets are not wired in this task (Phase 5 / 03 will add actor set selection to the run UI). Sequential "Run all" sends one POST per descendant leaf, waiting for each to resolve before firing the next.

### Existing component interfaces (unchanged)

These component signatures from Phase 1 continue to work as-is. The tree component renders status icons, run buttons, and aggregate counts by reading the new fields on `TreeNode` — no prop signature changes needed:

- `<ProjectTree root={TreeNode | null} activeSelection={string | null} expandedPaths={Set<string>} onSelect={fn} onToggleExpand={fn} />` — internally renders status UI per the extended TreeNode shape.
- `<StatusBar projectPath={string | null} runningCount={number} />` — the `runningCount` prop was already a number; Phase 1 always passed 0. This task passes the live count computed from tree data.
- `<MainContent selectedNode={TreeNode | null} projectPath={string} />` — conditionally renders `<ExecutionBanner>` before `<MarkdownViewer>` when `selectedNode.last_run` exists.

## Not in Scope

- **The `POST /projects/{id}/run` endpoint on ashd** — building the HTTP handler that spawns ash processes and returns `task_id`. **Phase 3 / 01** (ashd run endpoint + ash spawning). This task sends POST requests to that endpoint and handles the response; it does not build the endpoint.

- **Execution state persistence in ashd** — the `GET /projects/{id}` tree response including per-leaf `status` and `last_run` fields. **Phase 3 / 02** (ashd execution state persistence). This task reads those fields from the tree JSON already returned by task 02; it does not define the persistence format.

- **Real-time WebSocket status patches** — receiving `{ op: "replace", path: "/action-plan/.../status", value: "running" }` via `/projects/{id}/ws` and applying them to the in-memory tree. **Phase 3 / 04** (execution status in WS patches). This task renders status from whatever tree data is in the store — initially mock data, later patches from task 04. Aggregate counts recompute on any tree data change, so they work with or without WS.

- **The monitor surface** — the full branch-monitoring view (summary bar, task list table with sortable rows, per-task pipeline expandable rows with actor step details) that replaces the action-plan branch placeholder in the main content panel. **Phase 4 / 01** (monitor surface component). This task adds the tree-level indicators (branch counts, aggregate icons) and the leaf-level execution banner; it does not build the dedicated monitor panel.

- **Cancel operation** — stopping a running task or all running tasks in a branch. The cancel/query mechanism uses `POST /projects/{id}/run` with a different payload method but is deferred until the ashd-ash protocol stabilizes (per tech decision 1a). Not in Phase 3.

- **Multi-select checkboxes and bulk action toolbar** — the UI/UX design (01-ui-ux.md:122-124) specifies checkboxes on hover for multi-select with a "Run selected" / "Cancel selected" toolbar. This was deferred from Phase 1 / 02 to this task, but the Phase 3 master plan and this task's builds do not include it. Deferred — not covered by any current task.

- **Agent/model override wiring in the run UI** — the `POST /projects/{id}/run` endpoint accepts optional `agent` and `model` fields, but the studio's run button sends only `task_path`. Override selection UI belongs to **Phase 5** (Actors), where the actor set selection determines the agent/model to use.

- **Actor set runs** — the endpoint also accepts `container_path` + `actor_set` for running an actor set over a container. The "Run all" button on a branch only sends per-leaf `task_path` POSTs. Actor set execution from the studio UI is a **Phase 5** concern, specifically when the actor management panel gains "Run actor set on container" controls.

- **Error toast/notification system** — this task surfaces run errors in the status bar text only. A dedicated notification system (toasts, error log panel) is not in current scope.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- None.

**Specific context:**
- Depends on Phase 1 / 02 (tree component) and Phase 1 / 04 (content routing).
- Develops with mock data for status; WS integration in 04.
- Status icons: ○ (pending), ⟳ (running), ✓ (passed), ✗ (failed).
- Sequential execution on run all (not parallel).
- Aggregate icon on branch: worst child status determines parent icon.
