# ash-studio — Operations

Builds on `01-core`. These phases are outlined, not fully detailed — known unknowns (assignment config format, override semantics, filtering/history) will be resolved by decisions made during the `01-core` phases. This document will be fully detailed after Phase 3 completes. Later plan: `03-quality-and-polish.md` (deferred).

---

## Phase 4 — Monitor surface

**Goal:** Rich execution oversight on action plan branch nodes.

**Depends on:** Phase 3 (execution data flowing, tree status working).

**Produces:** Selecting an action plan branch node shows a monitor surface: summary bar with aggregated counts and batch controls, flat sortable task list table, expandable per-task pipeline view with per-actor results via the on-demand telemetry WebSocket.

**Known unknowns:** Filtering controls, batch operations, historical run browsing — deferred until telemetry storage and query patterns are known.

### 01 — Monitor surface component

Builds the monitor surface rendered when an action plan branch node is selected.

- **Summary bar:** branch name, aggregated counts with icons, "Run all" and "Cancel all" buttons.
- **Task list table:** flat list of descendant leaf tasks. Columns: task name (path relative to branch), status icon, last-run duration, timestamp. Sorted: failed first, then running, then pending, then passed. Click row → navigate tree to task leaf.
- Data sourced from the in-memory tree cache (populated by REST + WS from `01-core`). No new ashd endpoints.

Tests: select branch with mixed-status children → summary shows correct counts, table lists tasks sorted correctly.

Estimated: ~300 LOC. Depends on Phase 1 (main content routing), Phase 3 (status data on tree).

### 02 — Telemetry WS + per-task pipeline

Adds the on-demand telemetry WebSocket and per-task actor pipeline view.

- **Telemetry WS connection:** connect to `/ash/{ash-id}/ws` when user expands per-task pipeline. ash-id from the run response (3.01). Disconnect on collapse or task completion.
- **Event parsing:** receive AgentCall/AgentResponse/Error events via ashd-ash protocol (asmd forwards without transformation). Parse into actor pipeline steps with name, agent, status, duration.
- **Per-task pipeline view:** expandable row showing ordered actor steps. Completed steps: stdout/stderr toggle. Failed steps: highlighted, stderr shown by default.

Tests: run task with actors → expand pipeline → events received, steps rendered. Failed actor → stderr expanded. Collapse → WS disconnected.

Estimated: ~250 LOC. Depends on Phase 3 (ash-id from run), Phase 4 / 01 (expandable rows).

---

## Phase 5 — Actor management

**Goal:** Manage the actor library — browse sets, edit actors, assign to containers.

**Depends on:** Phase 1 (tree, markdown viewer), Phase 2 (editing reuse), Phase 3 (execution reuse). Phase 4 is not a dependency.

**Produces:** Actors as a top-level tree node with named sets and sub-sets. Actor editing via the existing cooperative editing flow. Assignment UI. Per-container inline overrides rendered as sub-nodes.

**Known unknowns:**
- Assignment config format — where and how actor-to-container bindings are stored. The UI will work with a placeholder file until the config mechanism is settled.
- Per-container override semantics — whether inline `actors/` overrides replace or supplement the global assignment. The UI renders overrides as informational only until semantics are decided.

### 01 — Actors tree + actor set structure

Extends the project tree to render the `actors/` directory as a top-level node with named sets, sub-sets, and actor markdown leaf files. Reuses existing tree rendering.

Tests: project with actors/ directory → Actors node with correct set/sub-set/file hierarchy. Select actor file → markdown rendered.

Estimated: ~200 LOC. Depends on Phase 1 (tree component). ashd-side data added in 03.

### 02 — Actor management panel + editing

Builds the actor management panel and assignment UI.

- **Actor management panel:** flat list of actors (name, agent, model, assigned containers as tags). Click actor → markdown viewer (reuses Phase 1+2 editing). Add/remove via toolbar.
- **Assignment UI:** multi-select dropdown per actor row (Goal, Design, Master-plan, Action-plan, Quality). Selection stored in placeholder file until config format finalized.
- **Per-container overrides:** inline `actors/` subdirectories rendered as sub-nodes. Override semantics TBD.

Tests: select Actors node → panel with actor list. Assign actor to Goal → tag appears. Select actor file → editing flow works.

Estimated: ~300 LOC. Depends on Phase 5 / 01 (actor tree), Phase 1+2 (markdown editing).

### 03 — ashd: actor discovery + assignment support

Extends ashd to include actor data in project responses.

- `GET /projects/{id}` includes `actors/` directory tree. Actor file frontmatter parsed as node metadata.
- Serves assignment configuration at `GET /projects/{id}/assignments`.

Tests: tree response includes Actors node with correct structure. Actor file metadata includes parsed frontmatter.

Estimated: ~200 LOC. Depends on Phase 1.01 (tree endpoint).
