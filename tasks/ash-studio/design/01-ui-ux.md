# ash-studio — UI/UX Design

## Layout

The studio is a single-window application with four persistent zones:

```
+---------------------------------------------------------------+
| [Projects] [Tab 1] [Tab 2]                           [+ New]  |
+---------------------------------------------------------------+
|                 |                                              |
|   Project Tree  |              Main Content                    |
|                 |                                              |
|   Project       |  Depends on selected node type:             |
|    Goal         |  - markdown viewer for file/container nodes  |
|     ...         |  - monitor surface for action plan branches  |
|    Design       |  - actor management for Actors node          |
|     ...         |  - quality dashboard for Quality node        |
|    Master Plan  |                                              |
|     ...         |                                              |
|    Action Plan  [2/5] ⟳                                 |
|     01-setup/   [2/2] ✓                                |
|      01-env.md  ✓                                      |
|      02-deps.md ✓                                      |
|     02-core/    [0/2] ⟳                                |
|      01-parser  ⟳                                      |
|      02-exec    ○                                      |
|     03-testing/ [0/1] ✗                                |
|      01-tests   ✗                                      |
|    Quality      |                                              |
|    Actors       |                                              |
|     ...         |                                              |
|                 |                                              |
+---------------------------------------------------------------+
| Status bar: project path  |  last refresh  |  2 tasks running  |
+---------------------------------------------------------------+
```

### Tab bar (top)

One tab per open project. Tabs behave like browser tabs: reorder by drag, close with a button or middle-click, a "+" to open a new project. A "Projects" entry at the far left provides a project picker/list to open existing or create new. The active tab determines which project tree and content are displayed.

### Project tree (left panel, resizable)

A single unified tree representing the project's planning and execution surface. Root node is the project name. Direct children are the aspect containers (Goal, Design, Master plan, Action plan, Quality). Each container expands to show its numbered markdown files and an `Actors` node listing its actor set.

Within the action plan sub-tree, every node carries execution state:

- **Leaf nodes** (task files) show individual task status: pending, running, passed, or failed.
- **Branch nodes** (grouping directories and the Action plan root) show aggregated counts: `[passed/total]` plus an indicator when any child is running or has a failure. The aggregation rolls up — a branch shows the combined status of all descendants.

Non-action-plan nodes (Goal, Design, Master plan files, Actors, Quality) do not carry execution status.

Nodes are a project model, not a file browser — they carry augmented state beyond the filesystem.

Note: the project's source code lives alongside this structure but is not represented in the tree. How the codebase relates to the plan (linking tasks to source files, surfacing code-level metrics) is an open question not yet addressed.

The tree is always visible. Selecting any node changes the main content panel.

### Main content (center, fills remaining space)

Renders content based on the selected tree node:

- **Container node (Goal, Design, Master plan)** — all numbered markdown files in the container are concatenated and rendered as one continuous document. Section-level cooperative editing is available.
- **Individual markdown file node** — the single file is rendered. Section-level cooperative editing is available.
- **Action plan leaf node** — the task's markdown file is rendered. Section-level cooperative editing is available. If the task is running or has failed, an execution status banner appears above the markdown.
- **Action plan branch node** (including Action plan root) — a monitor surface showing aggregated execution status, task list, and operations for the selected branch. See Monitor Surface below.
- **Actors container node** — actor management panel: list of defined actors, creation, editing via markdown viewer (each actor is a markdown file). Assignment controls to bind actors to specific aspect containers. Per-container `actors/` overrides appear as sub-nodes under the container they override, similar to other markdown files.
- **Quality container node** — quality dashboard. Design depends on the quality framework data model; see Envisioned.

### Status bar (bottom)

Shows: project root path, file last-refresh timestamp, and a running-operations indicator ("2 actors running...", "task executing...").

---

## Visual Styles

The studio must feel like a native desktop tool, not a web page. Visual style follows VS Code's conventions to reinforce this identity and provide a familiar, professional working environment.

### Desktop-app look and feel

- **No rounded corners or cards.** Panels, buttons, inputs, and overlays use sharp corners (`border-radius: 0`) — VS Code uses 1–2px rounding at most for specific controls, never the pill/card aesthetic of consumer web apps.
- **Flat, muted surfaces.** Backgrounds are flat colors without gradient or shadow depth. The tree, content area, and status bar form a single continuous surface — no drop shadows or elevation layers separating panels. The only visual separation between zones is a 1px border line.
- **Thin, compact chrome.** The tab bar, status bar, and tree panel use minimal padding and thin borders (1px). No oversized headers, no generous whitespace. Density matches a code editor, not a marketing website.
- **No animated transitions on layout.** Content switches immediately on selection. The "Working..." indicator is a simple spinner overlay. No page transitions, no fade-in/fade-out of panels.

### Color scheme

Follows VS Code Dark+ (Default Dark) color palette:

| Token | Value | Usage |
|-------|-------|-------|
| `--bg-primary` | `#1e1e1e` | Editor background, content panel |
| `--bg-secondary` | `#252526` | Sidebar, tree panel, tab bar |
| `--bg-tertiary` | `#2d2d2d` | Status bar, input fields |
| `--border` | `#3c3c3c` | Panel borders, separators |
| `--fg-primary` | `#cccccc` | Primary text |
| `--fg-secondary` | `#858585` | Secondary text, tree node labels |
| `--fg-muted` | `#6a6a6a` | Placeholder text, disabled state |
| `--accent` | `#007acc` | Selection highlight, focus rings, links |
| `--accent-dim` | `#094771` | Inactive selection (tree focus lost) |
| `--success` | `#4ec9b0` | Passed checkmark |
| `--warning` | `#cca700` | Warnings |
| `--error` | `#f44747` | Failed X, error text |
| `--running` | `#3794ff` | Spinner, running state |

Status dots on the tree: pending (`#6a6a6a`), running (`#3794ff`), passed (`#4ec9b0`), failed (`#f44747`).

Selection highlight on tree nodes and text follows the `--accent` / `--accent-dim` convention.

### Typography

- **Font family:** `"Cascadia Code", "Fira Code", "JetBrains Mono", "Consolas", "Courier New", monospace` — matching VS Code's default monospace stack.
- **Font size:** `13px` for tree labels, status bar, tab bar, and UI chrome. `14px` for markdown body text in the content panel. Code blocks use `13px`.
- **Line height:** `1.5` for markdown body text; `1.4` for UI chrome.
- **Font weight:** `400` for body and UI; `600` for section headings in markdown.
- **Tabular figures:** `font-variant-numeric: tabular-nums` on status counts, durations, and timestamps so digits align when values change.

### Markdown rendering

The markdown content panel renders GFM faithfully with VS Code's Markdown Preview styling:
- Headings use the foreground text color at increasing sizes (`h1` 1.5em, `h2` 1.3em, `h3` 1.15em), bold, with a bottom border for `h1`/`h2`.
- Code blocks use `--bg-tertiary` background with syntax highlighting colors matching VS Code's Dark+ theme.
- Blockquotes get a left border in `--accent` and muted text.
- Links are rendered in `--accent` with no underline until hover.
- Tables use `--border` for cell borders with alternating row backgrounds (`--bg-primary` / `--bg-secondary`).

---

## Tree Node Anatomy

### Leaf nodes (task files, Actors nodes)

```
[ ]  Node Label                    [status icon] [▶ run]
```

- **Node label** — file name (without number prefix) or container title.
- **Status indicator** — pending (grey dot), running (spinner), passed (green check), failed (red X).
- **Run button** — triggers execution for that node. Hidden while already running.

### Branch nodes (grouping directories, Action plan root)

```
[►]  Node Label  [passed/total]    [aggregate icon] [▶ run all]
```

- **Expand/collapse toggle** — chevron, toggles child visibility.
- **Node label** — directory name or container title.
- **Aggregated count** — `[passed/total]`, e.g. `[3/5]`. Updates as children complete.
- **Aggregate icon** — reflects the worst status among descendants: spinner if any child is running, red X if any child failed, green check if all passed, grey dot if all pending.
- **Run all button** — triggers execution of all descendant tasks. Hidden while any child is running.

Context menu (right-click) on any node: Run, Cancel, Open in file manager, Copy path, Refresh.

---

## Tree Interactions

### Navigation

- **Click node label** — selects the node. Main content updates to show the corresponding view. Previous selection is deselected.
- **Arrow keys** — navigate up/down through visible nodes. Enter selects. Left collapses, Right expands.
- **Double-click leaf** — opens the markdown file in the default OS editor (convenience escape hatch).

### Status on the tree

All action plan nodes — leaves and branches — update in real time as ash telemetry events arrive. Leaf nodes show individual task status; branch nodes aggregate from their descendants. The tree itself is the primary monitor: a glance at the Action plan sub-tree gives immediate awareness of execution state across the project.

A toggle at the top of the tree switches between "show status" (default) and "hide status" (clean view for navigation or planning, status data still collected in background).

Selecting any action plan branch node reveals the full Monitor Surface in the main content panel (see below).

### Multi-select

Checkboxes appear on hover near each node label. Checking multiple nodes enables bulk actions in a toolbar that appears above the tree: "Run selected", "Cancel selected".

---

## Main Content Views

### Markdown viewer (container, file, and action plan leaf nodes)

Rendered markdown with section-level interaction.

**Section selection:**
- Click a section heading or the whitespace beside it to select that section. Selected sections gain a background highlight.
- Click elsewhere or press Escape to deselect.
- Sub-sections nest — selecting a parent section implicitly includes its sub-sections; selecting a sub-section is scoped to that sub-section only.

**Floating instruction box:**
- Appears attached to the selected section heading. A text input field and a Send button.
- Type instructions or feedback. Press Enter or click Send.
- Brief "Working..." indicator. The coding agent edits the file on disk.
- The viewer refreshes to show the result. No diff, no accept/reject — changes land inline.
- Re-select and iterate until satisfied.

**Concatenation (container nodes):**
- Files in the container are read in numbered order and rendered as one continuous document. File boundaries are not visually exposed.

### Monitor surface (action plan branch nodes)

Shown when an action plan branch node (grouping directory or the Action plan root) is selected. This is the dedicated surface for execution oversight and control.

**Branch summary bar (top):**
- Branch name (directory label)
- Aggregated counts: `3 passed  ·  1 running  ·  1 failed  ·  2 pending`, each with the corresponding status icon
- A "Run all" button that triggers every descendant task sequentially. Disabled while any child is running.
- A "Cancel all" button that stops all running descendants. Hidden when nothing is running.

**Task list (main area):**
- A flat table of all descendant leaf tasks within the branch, one row per task.
- Columns: task name (relative path from the branch), status icon, last-run duration, timestamp of last run.
- Rows are sortable by status (failed first, then running, then pending/passed).
- Click a row to select that task's leaf node in the tree (navigating the tree to it).

**Per-task pipeline (expandable row):**
- Clicking the expand toggle on a task row reveals the actor pipeline within that task: each actor step with its name, agent, status, and duration.
- For completed runs, stdout/stderr are available via a toggle.
- For failed runs, the failing actor step is highlighted and its stderr is shown by default.

Filtering controls, batch operation options, and historical run browsing will be detailed once the ash telemetry pipeline is stable and real data shapes are known.

### Actor management (Actors container node)

Shown when the top-level Actors container node is selected. This is the primary surface for managing actors and their assignments.

**Actor list (main area):**
- A flat list of all defined actors, one row per actor markdown file.
- Columns: actor name (file stem), agent, model, and assigned containers (tags showing which aspects this actor is bound to).
- Clicking an actor row selects its markdown file (opens in the markdown viewer for section-level editing).
- Add/remove actors via buttons on the toolbar.

**Assignment:**
- Multi-select dropdown on each actor row to assign it to one or more aspect containers (Goal, Design, Master plan, Action plan, Quality).
- Assignment is stored as configuration — the exact config format is TBD.

**Per-container overrides:**
- An `actors/` subdirectory inside any individual aspect container acts as an inline override. The studio shows these as sub-nodes under that container, rendered like any other markdown files. Override semantics (replace vs. supplement the global assignment) are TBD.

---

## Cooperative Editing Flow

The flow is uniform for every markdown node in the tree:

1. **Select** a section in the rendered markdown.
2. **Instruct** via the floating input box. Send.
3. **Wait** — brief "Working..." state. The coding agent edits the file.
4. **Review** — content refreshes inline. No diff, no accept/reject.
5. **Iterate** — re-select, instruct again until satisfied.

This flow never involves: diff views, side-by-side comparison, accept/reject buttons, manual save, or version branching from the UI. The file on disk is the source of truth; the viewer always shows the current file state.

---

## Multi-project (Tabs)

- Each tab is an independent workspace with its own project tree state (expansion, selection, scroll position).
- Switching tabs preserves state. Closing a tab discards it; a confirmation dialog warns if tasks or actors are running.
- The tab label shows the project directory name. Hover shows the full path.

---

## States and Feedback

- **Pending** — grey dot
- **Running** — animated spinner, "Working..." or "Running..." label
- **Done (success)** — green checkmark, brief highlight pulse
- **Done (failure)** — red X, click to expand error details (stdout/stderr)
- **Stale** — dimmed icon; displayed content may be out of date (file changed on disk while not in focus)

The status bar aggregates all running operations across tabs. Returns to idle when all complete.

---

## Envisioned

The following depend on decisions or data shapes not yet available. They are captured here as intended direction, not formalized design.

### Quality dashboard

Selecting the Quality container node renders quality scores and trends. Expected: dimension list with current/previous scores and trend arrows, per-dimension drill-down to per-task breakdowns, time-series sparklines. The exact visualization depends on the quality framework data model.

### Other known unknowns

- **Actor assignment config format** — assignment is stored externally from file location, but the config mechanism (file, format, location) is not yet designed.
- **Per-container actor override semantics** — whether per-container `actors/` replaces or supplements the global assignment.
- **Codebase representation** — how the project's source code appears in or alongside the tree.
- **Stale detection trigger** — the mechanism for detecting out-of-date content depends on file-watching implementation.
- **Monitor surface filtering and history** — filtering controls, batch operations, and historical run browsing depend on telemetry storage and query patterns not yet defined.
