# ash-studio — Core

A rolling plan. Detail is earned by proximity. `01-core` covers the phases that are solid and grounded with all dependencies settled. Later files (`02-operations.md`, `03-quality-and-polish.md`) will be detailed as prior rounds complete and unknowns resolve.

```
01-core (this doc)              02-operations (next)             03-quality-and-polish (deferred)
│                               │                                │
├── Phase 1 ── Static viewer ───┤                                │
│   │                            │                                │
│   ├── Phase 2 ── Coop edit ───┤                                │
│   │   │                        │                                │
│   └── Phase 3 ── Execution ───┤                                │
│       │                        │                                │
│       ├────────────────────────┤                                │
│       │                        ├── Phase 4 ── Monitor ─────────┤
│       │                        │   │                            │
│       └────────────────────────┤   ├── Phase 6 ── Quality ─────┤
│                                │   │                            │
│                                └── Phase 5 ── Actors ──────────┤
│                                    │                            │
└────────────────────────────────────┤                            │
                                     └────────────────────────────┘
```

---

## Phase 1 — Static project viewer

**Goal:** Open a project, see the tree, click files, view rendered markdown. Proves the full architecture (browser → ashd → filesystem) with read-only viewing. No execution, no editing, no status.

**Depends on:** Nothing.

**Produces:** A working PWA where the user pastes a project path, sees the full project tree in the left panel, clicks any file to view its rendered markdown in the main panel with syntax highlighting and mermaid chart support.

**Known unknowns:** None. All decisions are settled. All UI/UX is formalized.

### 01 — ashd: web server + project endpoints

Builds the ashd-side HTTP server that serves the PWA and exposes project endpoints.

- HTTP server framework (actix-web or axum)
- Serve PWA static assets (HTML, JS, CSS, WASM) from an embedded path
- `GET /projects/{id}` → walk project directory, return tree structure as JSON (container names, file names, no content)
- `GET /projects/{id}/file?path=...` → return raw markdown file content
- `POST /projects` → accept `{ "path": "..." }`, validate path, return tree. If path lacks `.ash/` directory, scaffold it (create `.ash/` with goal/, design/, master-plan/, action-plan/, quality/, actors/ containers, minimal config file). Scaffolding is a single-function coded path — deterministic, minimal footprint.
- **Project persistence:** on `POST /projects`, persist the project path → ID mapping to a flat JSON file (`~/.ashd/projects.json`). On ashd startup, read the file and pre-populate the project registry so `GET /projects/{id}` works immediately without re-opening. A page refresh in the studio should not lose open projects.
- HTTP status codes signal success or error. Success responses return data directly as JSON. Error responses return `{ "error": "message" }` with appropriate 4xx/5xx status.

Tests: `curl` against each endpoint — tree JSON matches directory structure, file content returned as text, open non-existent path returns error, open bare path triggers scaffold then returns tree. Restart ashd → previously opened projects accessible by ID without re-opening.

Estimated: ~230 LOC.

### 02 — Studio: app shell + project tree

Builds the React application shell: layout, tab bar, project tree component, and project opening flow.

- Vite + React setup with plain CSS (no CSS-in-JS, no framework layout library)
- **Layout:** four persistent zones — tab bar (top), project tree (left, resizable), main content (center), status bar (bottom). Uses CSS grid.
- **Tab bar:** render tabs from in-memory state array. Click to switch active tab. "+" button to open new project (shows text input overlay). Close button per tab. Active tab highlighted.
- **Project opening:** text input accepts a filesystem path string. On submit, `POST /projects` to ashd with path. On response, add new tab with the returned tree data. On error, show inline error message. On "bare path" prompt from ashd, show confirmation dialog before scaffold.
- **Project tree:** recursive React component. Accepts tree data as props. Renders root → containers → files. Expand/collapse with chevron. Click node label to select (highlight). Arrow key navigation (up/down, enter to select, left collapse, right expand). No status indicators yet (Phase 3). No execution buttons yet.
- **Tab isolation:** each tab stores its own tree data, active selection, and expansion state in the plain JS store. Switching tabs preserves state. Closing tab removes it from store.
- **Status bar:** displays active project path (left) and placeholder refresh indicator (right). Running-operations counter stub (always 0 until Phase 3).

Tests: render tree from fixture JSON → correct structure displayed. Click file node → node highlighted. Open/close/switch tabs → tree state preserved per tab. Text input → POST fires → tree loaded on success. Error response → error message shown.

Estimated: ~400 LOC. Develops against mock data initially (fixture JSON for tree structure). Integration with real ashd in 04.

### 03 — Studio: markdown viewer

Builds the markdown rendering pipeline: section parser, markdown-it renderer, section selection, code block handling.

- **Section parser:** pure function that takes raw markdown string, returns a section tree — each node has heading text, heading level, start/end line numbers, body text (between this heading and next heading of equal or higher level). Walks line-by-line, tracks heading hierarchy. No full markdown AST — headings alone define the tree.
- **markdown-it integration:** configure `markdown-it` with GFM tables, task lists. `highlight.js` for syntax highlighting on fenced code blocks. Mermaid ` ```mermaid ` blocks detected by language tag, rendered client-side to SVG via mermaid library, inlined.
- **Section-by-section renderer:** React component. Accepts section tree and raw markdown. Renders each section as a `<section data-heading="..." data-lines="X-Y">` block with a heading element and rendered body HTML. Sections separated by visual dividers. On content update, only re-renders changed sections.
- **Section selection:** click heading area → add `data-selected` attribute → CSS highlight. Click elsewhere or Escape → remove selection. Parent sections implicitly include sub-sections in selection scope. Sub-section selection is scoped to that sub-section.
- **Line number anchoring:** each section node's `data-lines` attribute stores the source line range. Exposed via callback for the instruction dispatch (Phase 2).

Tests: parser extracts headings correctly from fixture markdown (nested headings, headings inside code blocks ignored). Rendered output matches expected HTML structure. Click heading → section highlighted. Escape → deselected. Mermaid block renders to SVG.

Estimated: ~350 LOC. Develops against fixture markdown files — no ashd dependency. Exports `<MarkdownViewer content={rawText} />` component consumed by 04.

### 04 — Studio: tree ↔ viewer integration

Wires the project tree to the markdown viewer, connecting selection in the tree to content in the main panel.

- **Main content routing:** React component that renders the correct view based on selected tree node type. Container node (Goal/Design/Master-plan) → fetch all numbered files from ashd, concatenate, render `<MarkdownViewer>`. Individual file node → fetch single file, render `<MarkdownViewer>`. Action plan leaf → same as file node. Action plan branch → placeholder (monitor surface in `02-operations`). Actors → placeholder (`02-operations`). Quality → placeholder (`03-quality-and-polish`).
- **Content loading:** on tree node select, call `GET /projects/{id}/file?path=...` to ashd. Show loading state while fetching. On response, pass content to viewer. Cache fetched content in session store (invalidated by WS patches in Phase 2).
- **Error states (per Decision 1c):** ashd unavailable → banner across top, tree shows last-known state. File unreadable → error message in content panel, tree functional. Markdown parse error → raw text displayed with warning, tree functional.
- **Status bar:** update with live project path and connection status.

Tests: select Goal container → ashd called for all files → concatenated markdown rendered. Select action plan leaf → single file rendered. Select branch node → placeholder shown. Kill ashd → error banner, tree remains (cached). Reconnect ashd → banner clears on next successful request.

Estimated: ~150 LOC. Pulls together 01, 02, 03 into a working end-to-end product.

---

## Phase 2 — Cooperative editing

**Goal:** The core human-AI interaction pattern. Select a section, type instructions, the coding agent edits the file, the viewer reflects the change — no diffs, no accept/reject.

**Depends on:** Phase 1 (needs tree, markdown viewer, section selection, content loading).

**Produces:** Section selection triggers a floating instruction box. Sending dispatches the instruction (with file path + line range, or document-level) to the coding agent. The agent writes to disk. ashd detects the change, pushes updated content via WebSocket. The viewer re-renders the affected section inline. A right-click menu on tree nodes provides quick-access operations (copy path, refresh, open in file manager).

### 01 — ashd: file watch + WS tree updates

Adds the WebSocket tree update endpoint and filesystem watching to ashd.

- `/projects/{id}/ws` WebSocket endpoint. On connect, ashd begins watching the project directory for changes.
- Filesystem watcher (inotify on Linux, polling fallback) detects file writes, creates, renames, and deletes within the project directory.
- **Content patches:** on file write, push an `"update"` patch with the new content.
- **Tree-structure patches:** on create/rename/delete, push a `"tree"` patch describing the structural mutation so the studio can update its in-memory tree cache without a full re-fetch.
- Execution status changes (Phase 3) will also flow through this endpoint — the infrastructure is built here, the status patch format is defined in Phase 3 / 04.
- Client disconnect: stop pushing to that socket.

Tests: connect WS client, modify a markdown file on disk → WS client receives content patch. Create/rename/delete a file → WS client receives tree-structure patch. Modify file outside project dir → no patch. Multiple clients → all receive.

Estimated: ~300 LOC. Depends on Phase 1 / 01 (web server infrastructure).

### 02 — Studio: cooperative editing UI

Adds the floating instruction box and instruction dispatch to the markdown viewer.

- **Floating instruction box:** React component rendered as a positioned overlay. Appears attached to the selected section's heading when a section is selected (Phase 1 already handles selection). Contains a resizable `<textarea>` and a "Send" button. Enter key or button click triggers send. Shift+Enter inserts a newline. Disappears on Escape or clicking elsewhere (deselect).
- **Instruction payload:** on send, constructs `{ filePath, lineRange: { start, end } | null, instruction }`. `lineRange` is parsed from the selected section's `data-lines` attribute when a section is selected; `null` when no section is selected (document-level revision). Dispatches to the coding agent.
- **Document-level revision:** when no section is selected and the user opens the instruction box (e.g. via a floating button or keyboard shortcut), the instruction dispatches with `lineRange: null` — the agent edits the entire document.
- **Coding agent dispatch:** calls `POST /projects/{id}/instruct` with the payload. The endpoint (built in 04) spawns opencode directly to write changes to disk. Stubbed as `console.log` until 04 is integrated.
- **"Working..." state:** after dispatch, the selected section (or the whole document for document-level dispatch) shows a brief "Working..." indicator (grey overlay with spinner). Clears when a WS file-change event arrives for that file (03), or times out after 30 seconds with a "no response" message.

Tests: select section → floating box appears. Type instruction + Enter → box disappears, "Working..." shown. Timeout → "no response". Deselect without sending → box disappears, no dispatch. Document-level dispatch (no section selected) → payload has `lineRange: null`, "Working..." shown on full document.

Estimated: ~200 LOC. Depends on Phase 1 / 03 (section selection), Phase 1 / 04 (content loading). Develops against mock WS events until 03.

### 03 — Studio: WS integration + live refresh

Connects the studio to ashd's tree update WebSocket and wires live content refresh.

- **WebSocket connection:** on tab open (after initial tree load via REST), open a WebSocket to `/projects/{id}/ws`. Store socket handle per tab in the plain JS store. On tab close, close the socket.
- **JSON patch handling:** on receiving a WS message, parse the JSON patch. Apply changes to the in-memory tree cache. If the currently displayed file was changed, re-render affected section(s) only.
- **Working state resolution:** when a file-change patch arrives for a file with "Working..." state (from 02), clear the state and trigger re-render.
- **Connection lifecycle:** on disconnect, re-fetch the full tree via REST on reconnect (no replay protocol). Show "reconnecting..." in status bar during reconnect.
- **Multiple tabs:** each tab maintains its own WS connection. Background tabs receive patches silently. Only active tab re-renders.

Tests: agent writes to file → WS patch arrives → affected section re-rendered. Disconnect → reconnect → tree re-fetched, viewer current. Two tabs open → both receive patches, only active tab re-renders.

Estimated: ~150 LOC. Depends on 01 (ashd WS), 02 (working state), Phase 1 / 04 (content loading).

### 04 — ashd: instruction dispatch endpoint

Adds a `POST` endpoint to ashd that receives instruction payloads from the studio and dispatches them to opencode for one-shot execution, replacing the `console.log` stub from 02.

- `POST /projects/{id}/instruct` accepts the instruction payload. Validates the payload (path within project, valid range, file exists). Spawns `opencode run` as a one-shot subprocess targeting the file, and returns `{ ok: true }` immediately — fire-and-forget. opencode writes changes to disk; the file watcher from 01 detects the write and pushes the update via WS. The studio's "Working..." state from 02 resolves when the patch arrives (03).

Tests: POST valid payload → `{ ok: true }`, opencode spawned with correct args. POST path outside project → 400. POST malformed range → 400. opencode writes to file → file watcher pushes WS patch → studio re-renders.

Estimated: ~100 LOC. Depends on 01 (WS endpoint + file watcher), 02 (instruction payload shape).

### 05 — Studio: tree right-click menu

Adds a context menu to the project tree, surfaced on right-click.

- **Context menu component:** a positioned overlay that appears at the cursor on right-click of any tree node. Contains menu items appropriate to the node type. Dismisses on click-away, Escape, or selecting an item.
- **Static operations (no dependencies):** "Copy path" (copies the node's reconstructed path to clipboard), "Refresh" (re-fetches tree from ashd), and for file/container nodes, "Open in file manager" (opens the path in the OS file browser via `POST /projects/{id}/open` — a thin ashd endpoint that runs `xdg-open` or equivalent).
- **Execution operations (stubs):** "Run" and "Run actors" appear on action plan and container nodes respectively, but are disabled stubs until Phase 3 and Phase 5 wire them.

Tests: right-click leaf node → menu appears with Copy path and Refresh. Right-click container → Open in file manager also present. Click Copy path → clipboard contains reconstructed path. Click-away → menu dismissed.

Estimated: ~100 LOC. Depends on Phase 1 / 02 (tree component). Self-contained — no backend changes for Copy path; `POST /projects/{id}/open` is a trivial ashd addition.

---

## Phase 3 — Execution

**Goal:** Run tasks and actor sets via ashd, see live execution status on tree nodes.

**Depends on:** Phase 1 (tree, ashd endpoints). Phase 2 WS infrastructure is used in 04 but execution works with manual refresh initially — 04 is not a dependency for 01-03.

**Produces:** Run buttons on action plan leaves and branch nodes. Click triggers `POST /run` to ashd. ashd spawns ash, tracks status, pushes status updates via WS patches. Tree nodes show spinners, checkmarks, or red X. Branch nodes aggregate descendant status.

### 01 — ashd: POST /projects/{id}/run + ash spawning

Adds the execution endpoint to ashd. Spawns ash instances for task execution.

- `POST /projects/{id}/run` accepts a rich payload with: task path (or container path for actor sets), agent override, model override, actor set name. Determines whether this is a task run or an actor set run from the payload.
- Spawns an ash instance as a subprocess with appropriate CLI arguments derived from the payload. Captures stdout, stderr, and exit code.
- Returns `{ "task_id": "t42" }` immediately — execution is asynchronous.
- The payload schema is modeled based on ash's current CLI interface. Documented as v1 — expected to evolve as the ashd-ash protocol stabilizes.

Tests: POST valid task path → ash spawned, task ID returned. POST invalid path → error. POST actor set → ash spawned with --actors flag. Concurrent POSTs → multiple instances, unique IDs.

Estimated: ~300 LOC. Depends on Phase 1 / 01 (web server). Testable without studio.

### 02 — ashd: execution state persistence

Tracks execution state in ashd so it survives restarts and can be served to the studio.

- In-process state store mapping task_id → { status, started_at, finished_at, exit_code, stdout, stderr, actor_results }.
- Status lifecycle: pending → running → passed | failed. Actor results populated as telemetry arrives (`02-operations` detail).
- Persistence: write state to a flat JSON file within the project's `.ash/` directory. Read on ashd startup. Deliberately simple — embedded DB can replace it later. File is a runtime artifact, gitignored within `.ash/`.
- State included in `GET /projects/{id}` tree response: each action plan leaf carries its current status and last-run metadata.

Tests: spawn task → status transitions through lifecycle. Restart ashd → tree returns persisted status. Run second task → history preserved.

Estimated: ~200 LOC. Depends on 01. Testable without studio.

### 03 — Studio: run buttons + tree status indicators

Adds execution controls and live status to the project tree and markdown viewer.

- **Run button (leaf nodes):** "▶" button on each action plan leaf. Click → `POST /projects/{id}/run`. Disabled while running (spinner replaces icon).
- **Run all button (branch nodes):** "▶ Run all" on action plan branches. Triggers sequential POSTs for descendant leaves. Disabled while any child runs.
- **Status icons:** leaf nodes — pending ○, running ⟳, passed ✓, failed ✗. Updated via WS tree patches (Phase 2 WS extended in 04).
- **Aggregated counts:** branch nodes `[passed/total]`, aggregate icon reflects worst descendant status.
- **Execution banner:** appears above markdown when viewing a leaf that ran. Shows status, duration, exit code. Failed tasks show stderr summary.
- **Status bar:** running-operations counter — "2 tasks running" / "idle".

Tests: click run → button disabled, spinner, status updates. Click run all → all descendants run sequentially. Branch count updates as children complete. Failed task → banner shows stderr.

Estimated: ~250 LOC. Depends on Phase 1 / 02 (tree), Phase 1 / 04 (content routing). Mock data for status; WS integration in 04.

### 04 — Studio: execution status in WS patches

Extends the Phase 2 WebSocket infrastructure to carry execution status updates.

- ashd includes execution status changes in JSON patches via `/projects/{id}/ws` (built in Phase 2 / 01). Patch format: `{ op: "replace", path: "/action-plan/.../status", value: "running" }`.
- Studio applies status patches to the in-memory tree cache, triggers re-render of affected tree nodes and execution banner if task is being viewed.
- Aggregate counts recompute as a pure function on tree data — no additional WS messages needed.

Tests: task runs → WS patch with status → tree node icon updates, branch count recalculates. Failed task → banner updates if task is being viewed.

Estimated: ~150 LOC. Depends on Phase 2 / 03 (WS infrastructure), 02 (ashd state), 03 (status UI).
