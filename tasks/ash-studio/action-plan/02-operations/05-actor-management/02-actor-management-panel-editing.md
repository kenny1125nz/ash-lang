# 02 — Actor management panel + editing

**Source:** master-plan/02-operations.md — Phase 5: Actor management
**Depends on:** Phase 5 / 01 (actor tree), Phase 1+2 (markdown editing)
**Estimated size:** ~300 LOC

## Goal

Build the actor management panel with a flat actor list, assignment UI, and per-container override rendering.

## Builds

- **Actor management panel:** flat list of actors (name, agent, model, assigned containers as tags). Click actor → markdown viewer (reuses Phase 1+2 editing). Add/remove via toolbar.
- **Assignment UI:** multi-select dropdown per actor row (Goal, Design, Master-plan, Action-plan, Quality). Selection stored in placeholder file until config format finalized.
- **Per-container overrides:** inline `actors/` subdirectories rendered as sub-nodes. Override semantics TBD — rendered as informational only until semantics are decided.

## Acceptance Criteria

1. **Actors node selection renders the management panel.** Selecting the top-level Actors container node in the project tree replaces the Phase 1 / 04 placeholder ("Actor management — Phase 5") with the actor management panel in the main content area. The panel is not embedded in the tree — it is the main content view, same as the markdown viewer is for file nodes. The panel renders when `selectedNode.type === "container" && selectedNode.name === "Actors"`.

2. **Flat actor list renders from tree data.** The panel renders a flat list of all actor markdown files across all sets and sub-sets as rows. Each row shows four columns: **actor name** (the file stem without number prefix, e.g. `validate` from `01-validate.md`), **agent** (sourced from the file's frontmatter — if metadata from task 03 is absent, display `"—"`), **model** (same source as agent), and **assigned containers** (rendered as colored tags — Goal, Design, Master-plan, Action-plan, Quality — one tag per container the actor is assigned to). Rows are sorted alphabetically by name. The actor's set membership (e.g. `planner/master_planning/`) is displayed as a secondary label or prefix on the name — not hidden, but not a dedicated column.

3. **Clicking an actor row opens markdown editing.** Selecting a row in the actor list sets `activeSelection` in the store to that actor's markdown file path and renders the `<MarkdownViewer>` for that file — the exact same viewer and cooperative editing flow from Phase 1 / 03 (markdown viewer) and Phase 2 / 02 (floating instruction box, dispatch stub). The panel's actor list is replaced by the markdown view. A "Back to actor list" control (breadcrumb or toolbar button) returns to the list view. The cooperative editing dispatch stub sends `{ filePath, lineRange, instruction }` — the actor file is edited just like any other markdown file, through the same coding-agent-writes-to-disk flow.

 4. **Assignment multi-select dropdown per row.** Each actor row has a multi-select dropdown that shows the five aspect containers (Goal, Design, Master-plan, Action-plan, Quality) as checkable items. Previously assigned containers are pre-checked. Checking or unchecking a container writes the full actor-to-containers mapping to the assignment placeholder file (a JSON file at `.ash/.assignments.json` or equivalent path served by ashd's `GET /projects/{id}/assignments`). The assignment data shape matches `AssignmentMap` (see Key Interfaces): a record keyed by ashd-relative actor path, with string-array values of assigned container names. If the placeholder file does not yet exist or cannot be written, the UI reflects the pending state locally and shows an inline warning — no data is lost if the write fails, but the assignment does not persist across sessions until the ashd endpoint (Phase 5 / 03) is operational. [GAP: 03-ashd-actor-discovery-assignment-support] Task 03 only defines `GET /projects/{id}/assignments` (read); a corresponding write endpoint (e.g. `POST` or `PUT`) is needed for the placeholder-file writes described here. Until that write endpoint exists, writes are attempted but expected to fail gracefully per the inline-warning behavior described here.

5. **Add/remove toolbar.** The panel toolbar has an "Add actor" button and a "Remove" button. "Add actor" opens a lightweight form: actor name, destination set/sub-set path (chosen from existing sets), and an optional agent/model presets. On submit, the toolbar stubs the creation via `console.log` with a payload shape `{ name, setPath, agent?, model? }` and appends a temporary row to the list (marked as unsaved). The actual file creation on disk is a placeholder until ashd exposes a write endpoint — the temporary row is removed on page unload or project close. "Remove" deletes the currently selected actor row's temporary entry; actual file deletion follows the same stub pattern.

6. **Per-container `actors/` override sub-nodes.** When the project tree includes inline `actors/` directories inside aspect containers (e.g. `.ash/goal/actors/01-review.md`), those directories render as expandable sub-nodes under their parent container, using the same `<ProjectTree>` recursive rendering. The sub-nodes are titled `Actors` (mirroring the top-level naming) and contain the same set → sub-set → file hierarchy. These override nodes are informational only at this stage — they render as standard tree nodes with no special override badge or warning. Override semantics (replace vs. supplement) are not implemented.

## Unit Tests

- **Actor list renders from a multi-set tree fixture.** Create a mock tree fixture where the top-level Actors container has two sets: `brainstorming/` containing two actor files (`01-assess.md`, `02-expand.md`) and `planner/master_planning/` containing one actor file (`01-validate.md`). Render the actor management panel with this fixture as input. Assert that all three actors appear as rows, each with a correct name column (stems without number prefixes), and that the set membership is visible as a secondary label (e.g. "validate" with label "planner / master_planning"). Guards flat-extraction of actor leaves from a nested set hierarchy — the key structural transformation of this task.

- **Assignment dropdown writes placeholder and renders tags.** Render a row for actor `01-assess.md` in set `brainstorming`. Open the multi-select dropdown, check "Goal" and "Design", then close. Assert that the row's assigned-container tags update to show "Goal" and "Design" colored tags. Assert that the placeholder file write was attempted with the AssignmentMap containing `{ "actors/brainstorming/01-assess.md": ["Goal", "Design"] }` (merged with other actors' existing assignments if any). Then re-open the dropdown and uncheck "Design". Assert the tag for "Design" disappears and the write payload now contains only `["Goal"]` for that actor path. Guards the bi-directional UI↔data flow through the dropdown.

- **Selecting an actor row transitions to markdown view.** Click the `01-validate.md` row in the actor list. Assert that the main content area now renders `<MarkdownViewer>` with the content for that file (fetched via `GET /projects/{id}/file?path=actors/planner/master_planning/01-validate.md`). Assert that the "Back to actor list" control is visible. Click the back control — assert the actor list panel is restored and the markdown viewer is unmounted. Guards the view-switching between list and editor within the actor management panel, verifying re-use of the Phase 1 / 04 content routing for the embedded markdown view.

- **Per-container override sub-nodes appear under parent container.** Provide a tree fixture where the Design container has an `actors/` child sub-directory containing one actor file (`01-review.md`). Render the tree. Expand the Design container. Assert that an `Actors` sub-node is visible under Design with a leaf child `01-review.md`. Assert that the top-level Actors container and this per-container Actors sub-node coexist — they are separate tree branches. Assert that selecting the per-container override's actor file routes to markdown the same as any other file node. Guards the dual-placement of actors in the tree (top-level library + per-container overrides) without conflating them.

## Key Interfaces / Data Structures

### Actor management panel component

```tsx
<ActorManagementPanel
  actorsNode={TreeNode}          // the top-level Actors container node (name: "Actors")
  onSelectActor={(path: string) => void}  // called when an actor row is clicked; sets activeSelection
  onBack={() => void}            // called when "Back to actor list" is clicked; returns to list view
  assignmentData={AssignmentMap | null}  // current assignment mapping, or null if not yet loaded
  onAssignmentChange={(assignments: AssignmentMap) => void}  // called when dropdown checks change
  projectPath={string}           // absolute project path, for constructing fetch URLs
/>
```

The component internally fetches actor file metadata (from the tree's `metadata` field when present from task 03) and manages the add/remove stub state. It does NOT manage `activeSelection` — that is owned by the store, updated via `onSelectActor`.

### Assignment placeholder file shape

Written to `.ash/.assignments.json` and served (once task 03 is complete) via `GET /projects/{id}/assignments`:

```ts
AssignmentMap = {
  [actorPath: string]: string[]  // key: ashd-relative path (e.g. "actors/brainstorming/01-assess.md"), value: ordered container names
}
```

The placeholder file is a flat JSON object. It is read on panel mount (if the file exists) to prime the dropdown pre-checks. Writes are attempted on every dropdown change. If the file does not exist on mount, the panel starts with no assignments — the first dropdown change creates the file.

### Per-container override tree shape

The per-container `actors/` override directory follows the same `TreeNode` structure as the top-level Actors container. No new types. The existing tree renderer from Phase 1 / 02 handles recursive rendering. The override node naming convention:

- Override container name: `"Actors"` (same display name as the top-level node, distinguished by path — e.g. `.ash/design/actors` vs. `ash/actors`)
- Override node path: `"ash/<container>/actors"` (e.g. `.ash/design/actors`)

The ordering in the tree: the override `Actors` sub-node appears as the last child of its parent container (after all numbered markdown files), consistent with the canonical container order's placement of Actors after Quality.

## Not in Scope

- **ashd-side actor data in tree responses** (`GET /projects/{id}/` including the `actors/` directory tree, parsing frontmatter as node metadata) — Phase 5 / 03 (ashd: actor discovery + assignment support). This task develops against the tree shape from task 01's mock fixture; actor metadata (agent, model) is consumed when present and shown as `"—"` when absent.
- **ashd assignment config endpoint** (`GET /projects/{id}/assignments`) — Phase 5 / 03. This task reads the placeholder file directly (if accessible) and stubs writes. Full integration with the ashd-served endpoint is deferred to 03.
- **ashd file creation/deletion endpoints** — not yet planned. The add/remove toolbar is a UI stub that logs payloads via `console.log`. Actual file operations on disk require a future ashd endpoint. The temporary UI state (rows marked as unsaved) does not survive page unload.
- **Override semantics** (whether per-container `actors/` replaces or supplements the global assignment) — unresolved known unknown, documented in the master plan. Per-container overrides are rendered as informational tree nodes only.
- **Actor assignment config format** — the placeholder file at `.ash/.assignments.json` being the final storage location; the design doc explicitly marks assignment config format as TBD.
- **Markdown viewer** (section parsing, rendering, selection, floating instruction box, dispatch stub) — Phase 1 / 03 (markdown viewer) and Phase 2 / 02 (cooperative editing UI). Reused as-is.
- **Main content routing** (the switch/router that selects view based on node type, content loading, caching, error boundaries) — Phase 1 / 04 (tree ↔ viewer integration). This task adds a new case to the existing router for the Actors node type; the router infrastructure itself is unchanged.
- **Actors tree node** (rendering the `actors/` directory as a top-level tree node with sets, sub-sets, and actor leaves) — Phase 5 / 01 (actors tree + actor set structure). This task consumes that tree structure as input.
- **Execution controls** (run buttons, status indicators on tree nodes) — Phase 3 / 03 (studio run buttons + tree status indicators). The actor management panel has no execution controls.
- **Quality dashboard** (replacing the Quality container node placeholder) — Phase 6 (03-quality-and-polish, deferred).
- **Monitor surface** (summary bar, task list table, per-task pipeline view) — Phase 4 / 01 (monitor surface component).

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- `01-core/` — static viewer, cooperative editing, and execution infrastructure

**Specific context:**
- Placeholder file for assignments until config mechanism is settled.
- Per-container overrides rendered as sub-nodes, override semantics TBD (replace vs supplement).
- Reuses the cooperative editing flow from Phase 2 for actor markdown files.
- Internal actor row shape (extracted from tree on mount, not a cross-task interface):

```ts
ActorRow = {
  name: string;                   // file stem without number prefix (e.g. "validate")
  path: string;                   // reconstructed path by walking tree (e.g. "actors/planner/master_planning/01-validate.md")
  setPath: string;                // parent set path (e.g. "planner/master_planning")
  agent: string | null;           // from node.metadata.agent, or null
  model: string | null;           // from node.metadata.model, or null
  assignedContainers: string[];   // from AssignmentMap[path], or empty
}
```

Extracted from the tree on mount by walking the Actors container's children recursively — a presentation concern, not a new data model on ashd.
