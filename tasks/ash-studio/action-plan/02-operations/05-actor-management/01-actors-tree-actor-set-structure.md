# 01 — Actors tree + actor set structure

**Source:** master-plan/02-operations.md — Phase 5: Actor management
**Depends on:** Phase 1 (tree component)
**Estimated size:** ~200 LOC

## Goal

Extend the project tree to render the `actors/` directory as a top-level node with named sets, sub-sets, and actor markdown leaf files.

## Builds

- Extend project tree rendering to include `actors/` directory as a top-level node.
- Render named sets as intermediate nodes, sub-sets as nested nodes, actor markdown files as leaf nodes.
- Reuse existing tree rendering components from Phase 1.

## Acceptance Criteria

1. **Actors container appears in the tree** as a top-level sibling to Goal, Design, Master-plan, Action-plan, and Quality — in that canonical order. The container is collapsible and responds to expand/collapse, click selection, and keyboard navigation identically to every other container in the tree.

2. **Full actor hierarchy renders from tree data.** Given a project with an `actors/` directory containing named sets (e.g., `brainstorming/`, `planner/`, `implementation/`, `quality/`), sub-sets within those sets (e.g., `planner/master_planning/`, `planner/task_refining/`), and numbered `.md` actor files, the tree renders: the Actors container → set containers (expandable) → sub-set containers (expandable) → actor file leaves. The structure matches the directory — no flattening, no truncation, no lost nesting.

3. **Selecting an actor `.md` file renders markdown.** Clicking an actor file leaf node loads and renders its content via the existing `<MarkdownViewer>` routing from Phase 1 / 04 (container concatenation, single-file fetch, content cache). There is no special actor-specific rendering — actor files are markdown like any other file node.

4. **Selecting the Actors container node shows the Phase 5 placeholder.** Per Phase 1 / 04 routing, selecting the Actors container renders the static text `"Actor management — Phase 5"` — the full management panel is built in task 02 of this phase.

5. **Zero impact on non-actor tree nodes.** Opening a project that has no `actors/` directory (empty or absent) still renders all other containers and files correctly. The Actors node is simply absent from the tree when the directory does not exist.

## Unit Tests

- **Actors hierarchy from mock fixture.** Create a mock tree fixture where the Actors container has children: `brainstorming/` (container) containing `01-assess.md` (file) and `02-expand.md` (file), `planner/` (container) containing `master_planning/` (sub-container) with `01-validate.md` (file), and `implementation/` (container) containing `01-review.md` (file). Render `<ProjectTree root={fixture} />` with the Actors container expanded. Assert all set containers, the nested sub-container, and all actor file leaves are visible in the rendered DOM. Assert the tree depth reaches four levels (root → Actors → planner → master_planning → 01-validate.md). Guards recursive rendering at arbitrary nesting depth — the key test for actor sets vs. the flat container/file nesting from Phase 1.

- **Actor file selection routes to markdown.** Using the same fixture, simulate a click on an actor file leaf node (`01-validate.md` under `planner/master_planning/`). Assert the `onSelect` callback is invoked with the correct node path (e.g., `"actors/planner/master_planning/01-validate.md"`) and that the content router fetches and renders markdown — no placeholder is shown. Guards that actor leaves follow the same routing logic as regular file nodes and are not treated as the Actors container placeholder.

- **No Actors node when directory is absent.** Render `<ProjectTree>` with a fixture that omits the Actors container entirely (same shape as the Phase 1 fixture: root with Goal and Design only, no Actors). Assert that no "Actors" label appears anywhere in the rendered tree and that all other containers and files render correctly. Guards against rendering a phantom Actors node when the project has no actor data.

## Key Interfaces / Data Structures

No new types are introduced. The actors hierarchy fits entirely within the existing `TreeNode` from Phase 1 / 02. Two constraints downstream tasks rely on:

- The Actors container **must** appear after Quality in the canonical container sort order: Goal, Design, Master-plan, Action-plan, Quality, Actors. This ordering is established by ashd's tree walk (Phase 1 / 01) and is not re-implemented here.
- Actor file nodes may carry an optional `metadata` field in the tree JSON once task 03 extends the ashd endpoint to parse frontmatter (TBD shape: `{ model, agent, role }`). This task does not produce that metadata — it is consumed as-is when present and ignored when absent. The tree component does not need to inspect or display actor metadata in this task; assignment UI in task 02 uses it.

## Not in Scope

- **ashd-side actor data in tree responses** (`GET /projects/{id}/` including the `actors/` directory tree, parsing frontmatter as node metadata) — Phase 5 / 03 (ashd: actor discovery + assignment support).
- **Actor management panel** (flat actor list, add/remove toolbar, assignment multi-select dropdown, container tags) — Phase 5 / 02 (actor management panel + editing).
- **Per-container `actors/` override sub-nodes** (inline `actors/` directories within Goal/Design/etc. containers rendered as sub-nodes) — Phase 5 / 02.
- **Actor assignment configuration** (`GET /projects/{id}/assignments`, placeholder config file) — Phase 5 / 03 (backend) and Phase 5 / 02 (UI).
- **Markdown viewer** (section parsing, rendering, section selection, floating instruction box) — Phase 1 / 03 (markdown viewer) and Phase 2 / 02 (cooperative editing UI).
- **Main content routing** (the switch/router that selects view based on node type) — Phase 1 / 04 (tree ↔ viewer integration). This task only ensures actor nodes participate correctly in that existing routing.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- `01-core/` — static viewer, cooperative editing, and execution infrastructure

**Specific context:**
- The `actors/` directory structure: `actors/<set-name>/<sub-set>/<actor-name>.md`.
- Tree rendering reuses the component from Phase 1 (Phase 1 / 02, Phase 1 / 04).
- The ashd endpoint for actor data is built separately in 03.
