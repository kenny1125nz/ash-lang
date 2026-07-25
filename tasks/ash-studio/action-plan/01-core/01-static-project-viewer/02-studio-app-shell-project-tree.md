# 02 — Studio: app shell + project tree

**Source:** master-plan/01-core.md — Phase 1: Static project viewer
**Depends on:** [none — develops against mock data; integration with real ashd in 04]
**Estimated size:** ~400 LOC

## Goal

Build the React application shell: layout, tab bar, project tree component, and project opening flow.

## Builds

- Vite + React setup with plain CSS (no CSS-in-JS, no framework layout library)
- **Layout:** four persistent zones — tab bar (top), project tree (left, resizable), main content (center), status bar (bottom). Uses CSS grid.
- **Tab bar:** render tabs from in-memory state array. Click to switch active tab. "+" button to open new project (shows text input overlay). Close button per tab. Active tab highlighted.
- **Project opening:** text input accepts a filesystem path string. On submit, `POST /projects` to ashd with `{ path }`. On response, add new tab with the returned tree data. On error, show inline error message. On "bare path" prompt from ashd, show confirmation dialog before scaffold. [CONFLICT: 01-ashd-web-server-project-endpoints] Task 01 currently auto-scaffolds bare paths (returns tree immediately, no prompt). Decision 9 specifies a two-step flow: ashd reports bare path, studio confirms, then ashd scaffolds. Task 01's `POST /projects` must implement the prompt-first flow for this task's confirmation-dialog behavior to work against a live ashd.
- **Project tree:** recursive React component. Accepts tree data as props. Renders root → containers → files. Expand/collapse with chevron. Click node label to select (highlight). Arrow key navigation (up/down, enter to select, left collapse, right expand). No status indicators yet (Phase 3). No execution buttons yet.
- **Tab isolation:** each tab stores its own tree data, active selection, and expansion state in the plain JS store. Switching tabs preserves state. Closing tab removes it from store.
- **Status bar:** displays active project path (left) and placeholder refresh indicator (right). Running-operations counter stub (always 0 until Phase 3).

## Acceptance Criteria

1. **Layout renders the four persistent zones:** tab bar (top), project tree (left, resizable via drag handle), main content area (center, renders "Select a node" placeholder when nothing is selected), and status bar (bottom). Resizing the tree panel preserves the CSS grid layout — other zones adapt to available space.

2. **Tab bar renders tabs from store state.** Clicking a tab switches the active tab and updates the displayed tree + status bar to that tab's project. The "+" button opens a text-input overlay for the project path. Each tab has a close button and is visually highlighted when active. Opening the same project path twice creates a second independent tab (no deduplication) — each tab has its own tree state.

3. **Project opening flow:** submitting a path in the text-input overlay sends `POST /projects` with `{ path }` to the ashd origin. On success (`{ ok: true, data: <tree> }`), a new tab is added with the returned tree data and becomes active. On error (`{ ok: false, error: "..." }`), an inline error message is shown in the overlay (the overlay stays open for retry). On a "bare path" response (ashd signals the path needs scaffolding — exact signal format to be defined by task 01 per Decision 9's two-step flow), a confirmation dialog appears; confirming triggers the scaffold via another POST; cancelling closes the overlay with no tab created.

4. **Project tree renders a recursive node structure.** Root node → container children → file leaves, using the JSON shape from `GET /projects/{id}/` (container nodes have `type: "container"`, `name`, `children: [...]`; file nodes have `type: "file"`, `name`, `path`). Expand/collapse toggles via chevron icon on containers. Clicking a node label selects it (highlight style). Arrow keys navigate up/down through visible nodes; Enter selects; Left collapses a container; Right expands a container. No status indicators — all nodes render without status dots, spinners, checkmarks, or X marks. No run buttons.

5. **Tab isolation via plain JS store:** each tab stores its own tree data, `activeSelection` (the selected node path or null), and expansion state (a set of expanded node paths). Switching tabs renders the tree for the new active tab with its selection and expansion restored. Closing a tab removes its entry from the store. Closing the last tab shows the empty-state layout (tab bar with only the "+" button, empty tree panel, empty content area).

6. **Status bar (left)** shows the active project's root path (last segment of the path, e.g. `my-project`). **Status bar (right)** shows a placeholder refresh indicator (static text or icon, non-interactive) and a running-operations counter stub that always reads "0 running" or equivalent — no dynamic value until Phase 3.

## Unit Tests

- **Tree renderer with fixture JSON:** create a mock tree fixture matching the ashd shape — root container "my-project" with children Goal (container), Design (container) each containing one file. Render `<ProjectTree data={fixture} />`. Assert the root label appears, expanding Goal shows its file child, clicking the file child adds the highlight class, clicking again on a different node moves the highlight. Guards recursive rendering, selection, and expand/collapse.

- **Tab isolation:** prime the store with two tabs, each having different tree fixture data and different `activeSelection` + expansion state. Switch to tab 1 → assert tab 1's tree is rendered, tab 1's selection is highlighted, tab 1's expansions are open. Switch to tab 2 → assert same for tab 2. Switch back to tab 1 → state still intact. Close tab 1 → only tab 2 remains in store, tab 2 becomes active. Guards per-tab state preservation and cleanup.

- **Keyboard navigation:** render a tree with three visible containers (expanded). Press ArrowDown three times → third container highlighted. Press Enter → container selected. Press ArrowRight → container expands (children become visible, next ArrowDown enters children). Press ArrowLeft → container collapses. Press ArrowUp → moves back to a parent or sibling. Guards keyboard accessibility per the UI/UX design's navigation spec.

## Key Interfaces / Data Structures

These interfaces are consumed by task 04 (tree ↔ viewer integration), task 03 (tree placeholder panels), Phase 3 / 03 (status indicators), and Phase 3 / 04 (WS status patches).

### Plain JS Store

The store is the single source of truth for the studio's session state. It is a plain JS object (or class) outside React — no hooks, no React context, no external state library.

```
store = {
  tabs: Tab[],           // ordered array; index 0 is leftmost
  activeTabId: string,   // ID of the currently displayed tab
}

Tab = {
  id: string,              // unique, generated on creation
  projectPath: string,     // absolute path from POST /projects
  treeRoot: TreeNode | null, // null until tree loads
  activeSelection: string | null, // selected node path (e.g. "Goal/01-vision")
  expandedPaths: Set<string>,     // set of expanded container node paths
}

TreeNode = {
  type: "container" | "file",
  name: string,              // display name (without number prefix for files)
  path: string,              // ashd-relative path (e.g. "ash/goal/01-vision.md")
  children?: TreeNode[],     // only on containers, sorted
}
```

The store emits change events. A single `useEffect` at the root subscribes; a single `useState` holds a snapshot. All components below root receive data via props and communicate via callbacks (`onSelect`, `onExpand`, `onCloseTab`, `onOpenProject`).

### Component Signatures (consumer-facing)

- `<AppShell />` — root component. Mounts the `useEffect` store subscription. Renders the CSS grid layout containing `<TabBar>`, `<ProjectTree>`, `<MainContent>`, `<StatusBar>`. Owns the project-opening overlay and confirmation dialog.

- `<TabBar tabs={Tab[]} activeTabId={string} onSwitchTab={fn} onCloseTab={fn} onNewProject={fn} />` — renders tabs from props. "+" button calls `onNewProject`.

- `<ProjectTree root={TreeNode | null} activeSelection={string | null} expandedPaths={Set<string>} onSelect={fn} onToggleExpand={fn} />` — recursive renderer. Each tree node receives its depth and callbacks. Returns null / empty state when `root` is null.

- `<StatusBar projectPath={string | null} runningCount={number} />` — renders the bottom bar. `runningCount` is always 0 in this task.

### Mock Fixture Shape (for development)

The tree fixture used during development matches the ashd tree JSON shape from task 01:

```json
{
  "type": "container",
  "name": "my-project",
  "path": "ash",
  "children": [
    {
      "type": "container",
      "name": "Goal",
      "path": "ash/goal",
      "children": [
        { "type": "file", "name": "01-vision", "path": "ash/goal/01-vision.md" }
      ]
    },
    {
      "type": "container",
      "name": "Design",
      "path": "ash/design",
      "children": [
        { "type": "file", "name": "01-ui-ux", "path": "ash/design/01-ui-ux.md" },
        { "type": "file", "name": "02-tech-decisions", "path": "ash/design/02-tech-decisions.md" }
      ]
    }
  ]
}
```

## Not in Scope

- **Tree node status indicators** (pending ○, running ⟳, passed ✓, failed ✗) — Phase 3 / 03 (studio run buttons + tree status indicators).
- **Run buttons** (leaf ▶, branch "▶ Run all") — Phase 3 / 03.
- **Aggregated counts** on branch nodes (`[passed/total]`) — Phase 3 / 03.
- **Multi-select checkboxes** and bulk action toolbar — Phase 3 / 03 (the tree interaction spec for checkboxes appears on hover but belongs with execution controls).
- **Main content routing** (rendering markdown viewer, placeholders for branch/actors/quality nodes in the center panel) — Task 04 (studio tree ↔ viewer integration).
- **Markdown viewer** itself (section parsing, rendering, selection) — Task 03.
- **Content loading from ashd** (fetching file content on node select, caching) — Task 04. This task only calls `POST /projects` for the opening flow; it does not fetch file content.
- **WebSocket connections** (`/projects/{id}/ws`) — Phase 2 / 03 (studio WS integration + live refresh).
- **Error banner for ashd unavailability** — Task 04 (handles the connection-level degrade per Decision 1c). This task handles only the inline error in the project-opening overlay.
- **Drag-to-reorder tabs** — not in Phase 1. The UI/UX design mentions it, but no task in Phase 1 or the master plan addresses it yet.
- **Middle-click to close tab** — same as above; not in current scope.
- **The ashd-side `POST /projects` endpoint** — Task 01. This task develops against the agreed JSON shapes, initially with `fetch` calls that will fail until task 01 is built; mock fixtures provide tree data in the interim.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- None.

**Specific context:**
- Develops against mock data initially (fixture JSON for tree structure). Integration with real ashd in 04.
- The plain JS store is a shared in-memory state management pattern (no Redux, MobX, etc.).
- This component is consumed by 04 (content routing), Phase 3 / 03 (run buttons), and Phase 3 / 04 (status patches).
