# 04 — Studio: tree ↔ viewer integration

**Source:** master-plan/01-core.md — Phase 1: Static project viewer
**Depends on:** 01, 02, 03
**Estimated size:** ~150 LOC

## Goal

Wire the project tree to the markdown viewer, connecting selection in the tree to content in the main panel. Pulls together 01, 02, 03 into a working end-to-end product.

## Builds

- **Main content routing:** React component that renders the correct view based on selected tree node type. Container node (Goal/Design/Master-plan) → fetch all numbered files from ashd, concatenate, render `<MarkdownViewer>`. Individual file node → fetch single file, render `<MarkdownViewer>`. Action plan leaf → same as file node. Action plan branch → placeholder (monitor surface in `02-operations`). Actors → placeholder (`02-operations`). Quality → placeholder (`03-quality-and-polish`).
- **Content loading:** on tree node select, reconstruct the file path by walking the tree from root to the selected node (joining node names with `/`), then call `GET /projects/{id}/file?path=...` to ashd. Show loading state while fetching. On response, pass content to viewer. Cache fetched content in session store keyed by the reconstructed path (invalidated by WS patches in Phase 2).
- **Error states (per Decision 1c):** ashd unavailable → banner across top, tree shows last-known state. File unreadable → error message in content panel, tree functional. Markdown parse error → raw text displayed with warning, tree functional.
- **Status bar:** update with live project path and connection status.

## Acceptance Criteria

1. **Container content routing.** Selecting Goal, Design, or Master-plan container node in the tree fetches all numbered markdown files from the container via `GET /projects/{id}/file?path=...` to ashd (one request per file), concatenates the raw text in numbered file order, and renders the result via `<MarkdownViewer content={concatenatedText} />`. File boundaries are not visually exposed in the rendered output — the container reads as one continuous document, per the UI/UX design.

2. **File and action plan leaf routing.** Selecting an individual markdown file node or an action plan leaf node fetches that single file via `GET /projects/{id}/file?path=...` and renders it via `<MarkdownViewer content={fileContent} />`.

3. **Placeholder for non-markdown nodes.** Selecting an action plan branch node renders a text placeholder ("Monitor surface — Phase 4"). Selecting the Actors node renders a placeholder ("Actor management — Phase 5"). Selecting the Quality node renders a placeholder ("Quality dashboard — Phase 6"). These are static text strings, not interactive components. Selecting the project root node shows a brief usage hint (e.g., "Select a file to view").

4. **Loading state.** While content is being fetched from ashd, the main content area displays a visible loading indicator (spinner, skeleton, or text). The previously rendered content is cleared — no stale content is shown while a fetch is in progress.

5. **Content caching.** Content fetched from ashd is cached in the in-memory session store keyed by file path (`ashdRelativePath` as the key). Re-selecting a tree node whose content is already cached does not trigger a new fetch — the cached content is rendered immediately. Caching is intentionally simple for Phase 1: no TTL, no eviction, no invalidation. It is invalidated by WS patches in Phase 2 / 03 (studio WS integration).

6. **ashd unavailable (Decision 1c).** When a fetch to ashd fails with a network error (not an HTTP 4xx/5xx response — the request itself cannot reach the server), a persistent error banner appears across the top of the application ("ashd unavailable — retrying…"). The project tree retains its last-known state (already loaded from the opening flow). The content area shows an error message. The status bar reflects the disconnected state. This banner persists across tab switches for the same project but clears on the next successful request to ashd.

7. **File unreadable (Decision 1c).** When ashd returns an HTTP error for a file request, the content area displays an error message with the ashd-provided error text. The project tree remains functional — other nodes can be selected, previously cached content remains viewable.

8. **Markdown render failure (Decision 1c).** If `<MarkdownViewer>` throws during render (e.g., malformed content that the parser or markdown-it cannot handle), the error boundary catches it. The raw markdown text is displayed in a `<pre>` block in the content area, accompanied by a non-blocking warning ("Render error — showing raw text"). The tree remains functional and other nodes can be selected. This does NOT apply to content loading errors (handled by criterion 7) — it applies only to rendering errors after successful fetch.

9. **Status bar updates.** The status bar's left side shows the active project's root path (from the store's `projectPath` field) — this was wired by task 02 for the initial open but must update on tab switch. The right side shows an ashd connection status indicator that reads "connected" by default and transitions to "disconnected" when a fetch fails with a network error (same trigger as the error banner), clearing back to "connected" on the next successful request.

## Unit Tests

- **Container concatenation routing.** Mock the fetch layer to return "File A content" for `.ash/goal/01-a.md` and "File B content" for `.ash/goal/02-b.md`. Create a mock tree where the Goal container has children named `.ash/goal/01-a.md` and `.ash/goal/02-b.md`. Call the content router with the Goal container node selected. Assert that two fetch calls were made (in order), that the concatenated content is `"File A content\nFile B content"` (or equivalent), and that `<MarkdownViewer>` is rendered with that concatenated string. Guards the container multi-fetch-and-concatenate path and file-number ordering.

- **Content cache hit / miss.** Prime the in-memory cache with `{ ".ash/goal/01-vision.md": "cached content" }`. Select a tree node with path `.ash/goal/01-vision.md`. Assert that no fetch is triggered and `<MarkdownViewer>` receives `"cached content"`. Then select a node with path `.ash/design/01-ui-ux.md` (not in cache). Assert that a fetch IS triggered. Guards the cache lookup before fetch, and that non-cached paths still hit the network.

- **ashd network error degrades gracefully.** Mock the fetch layer to reject with a `TypeError` (simulating a network failure — not an HTTP response). Render the root `<AppShell>` with an active tab and a selected file node. Assert that the error banner renders in the DOM with "ashd unavailable" text, the status bar shows "disconnected", and the tree nodes remain present (not removed or replaced by generic error). Then clear the mock rejection so the next fetch succeeds. Select another file node. Assert the banner is removed and the status bar shows "connected". Guards the full degrade/recover cycle per Decision 1c.

- **Markdown render error boundary catches failure.** Provide `<MarkdownViewer>` with content that the section parser cannot process (e.g., content that causes `markdown-it` to throw). Assert that the error boundary catches the throw — the rendered output contains the raw markdown text in a `<pre>` element and a warning message, not a white screen or React error overlay. Assert that the tree component in the same layout is still rendered and interactive. Guards the "degrade, don't crash" principle for render failures.

## Key Interfaces / Data Structures

### Main content router

A switch/router component that selects the correct view for the currently selected tree node. Consumed by `<AppShell>` from task 02 (the main content area slot).

```tsx
<MainContent
  selectedNode={TreeNode | null}
  projectPath={string}
/>
```

This component internally manages fetch state (loading / content / error) and the in-memory content cache. It delegates rendering to one of:

- `<MarkdownViewer content={string} />` — for container, file, and action plan leaf nodes
- Placeholder text (static string) — for action plan branch, Actors, Quality, and root nodes
- Loading indicator — during fetch
- Error display — on fetch failure or file unreadable

The component does NOT own `selectedNode` — it receives it as a prop from the store snapshot, set by `<ProjectTree onSelect={...}>`.

### Content cache (in-memory, session-scoped)

A key-value map held in the plain JS store (not in React state):

```
contentCache: Record<string, string>  // key: ashdRelativePath, value: raw markdown text
```

The cache is populated on each successful `GET /projects/{id}/file?path=...` response, keyed by the reconstructed path. Read-before-fetch on every node selection. Two reads of the same path from two different tabs sharing the same project cache will serve the cached value (tabs for the same project share the cache; different projects have independent caches per tab).

The cache is intentionally NOT invalidated in this task. Phase 2 / 03 (WS integration) adds invalidation when file-change patches arrive.

### Error boundary

A React error boundary component wrapping `<MarkdownViewer>`:

```tsx
<MarkdownErrorBoundary rawContent={string}>
  <MarkdownViewer content={string} />
</MarkdownErrorBoundary>
```

When `<MarkdownViewer>` throws during render, the boundary catches the error and renders a fallback: the raw markdown content in a `<pre>` block plus a warning message. The boundary receives `rawContent` as a prop so it can display the raw text in the fallback UI without trying to re-render the viewer (which would recurse).

### Placeholder texts

Static strings, not components:

| Node type | Placeholder text |
|---|---|
| Action plan branch | "Monitor surface — Phase 4" |
| Actors container | "Actor management — Phase 5" |
| Quality container | "Quality dashboard — Phase 6" |
| Project root | "Select a file to view" |

### ashd fetch shape

The component calls `GET /projects/{id}/file?path=<ashdRelativePath>` as defined by task 01. Success: HTTP 200, body is the raw file content string. Error: HTTP 4xx/5xx, body is `{ "error": "<message>" }`. Network failure (server unreachable): the fetch Promise rejects — treated as ashd-unavailable, not file-unreadable.

## Not in Scope

- **WebSocket connection** (`/projects/{id}/ws` JSON patch updates for live file changes) — Phase 2 / 03 (studio WS integration + live refresh). This task only uses REST fetches on node selection.
- **Content cache invalidation** (clearing cached entries when WS file-change patches arrive) — Phase 2 / 03. The cache built here is deliberately simple and awaits WS-driven invalidation.
- **Floating instruction box** (text input overlay on selected section, "Working..." state) — Phase 2 / 02 (studio cooperative editing UI).
- **Coding agent dispatch** (`{ filePath, lineRange, instruction }` payload delivery) — Phase 2 / 02.
- **Section-level re-render on WS patches** (re-rendering only the changed section, not the full document) — Phase 2 / 03.
- **Run buttons** (▶ on action plan leaves, "▶ Run all" on branches) — Phase 3 / 03 (studio run buttons + tree status indicators).
- **Tree node status indicators** (pending ○, running ⟳, passed ✓, failed ✗, aggregated counts on branches) — Phase 3 / 03.
- **Status bar running-operations counter** (dynamic "2 tasks running" / "idle") — Phase 3 / 03. The counter remains the task 02 stub ("0 running").
- **Monitor surface** (summary bar, task list table, per-task pipeline expandable rows) replacing the action plan branch placeholder — Phase 4 / 01 (monitor surface component).
- **Actor management panel** (actor list, assignment controls, editing) replacing the Actors placeholder — Phase 5 / 02 (actor management panel + editing).
- **Quality dashboard** replacing the Quality placeholder — Phase 6 (03-quality-and-polish, deferred).
- **Execution status banner** above rendered markdown for running/failed tasks — Phase 3 / 03.
- **Content concatenation separator** between files in a container view — per the UI/UX design, container concatenation has no visual file boundaries. This task does NOT introduce any.
- **Drag-to-reorder tabs or middle-click-to-close** — not in Phase 1 scope.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- None.

**Specific context:**
- Consumes: `<MarkdownViewer>` from 03, tree component from 02, ashd endpoints from 01.
- Content caching in session store — invalidated by WS patches in Phase 2 / 03.
- Placeholder nodes (action plan branch, actors, quality) are stubs for later rounds.
- Error handling follows Decision 1c: graceful degradation at every level.
