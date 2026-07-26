# 03 — Studio: WS integration + live refresh

**Source:** master-plan/01-core.md — Phase 2: Cooperative editing
**Depends on:** 01, 02, Phase 1 / 04
**Estimated size:** ~150 LOC

## Goal

Connect the studio to ashd's tree update WebSocket and wire live content refresh.

## Builds

- **WebSocket connection:** on tab open (after initial tree load via REST), open a WebSocket to `/projects/{id}/ws`. Store socket handle per tab in the plain JS store. On tab close, close the socket.
- **JSON patch handling:** on receiving a WS message, parse the JSON patch. Apply changes to the in-memory content cache. If the currently displayed file was changed, re-render affected section(s) only.
- **Working state resolution:** when a file-change patch arrives for a file with "Working..." state (from 02), clear the state and trigger re-render.
- **Connection lifecycle:** on disconnect, re-fetch the full tree via REST on reconnect (no replay protocol). Show "reconnecting..." in status bar during reconnect.
- **Multiple tabs:** each tab maintains its own WS connection. Background tabs receive patches silently. Only active tab re-renders.

## Acceptance Criteria

1. **WS connection per tab.** After a tab's initial tree load via REST (`GET /projects/{id}/`), a WebSocket is opened to `ws://<ashd>/projects/{id}/ws`. The socket handle is stored on the tab's entry in the plain JS store. Closing a tab (via close button or middle-click) closes the socket. Switching between tabs does not close or re-open background-tab sockets — they remain connected.

2. **File-change patch → tree cache update + targeted re-render.** On receiving a WS text frame with `{ "op": "update", "path": "...", "value": "..." }`, the handler:
   - Updates `contentCache[path]` to the new `value` (the Phase 1 / 04 content cache, keyed by ashd-relative path).
   - If `path` matches the file currently displayed in the active tab's viewer, re-renders only the affected `<section>` elements within `<MarkdownViewer>` — not the full document. Section identification uses the `data-lines` attribute approach from Phase 1 / 03; only sections whose line ranges intersect the changed region re-render.
   - If `path` does not match the currently displayed file, the cache is updated silently with no re-render.

3. **"Working..." state cleared by incoming patch.** When a file-change patch arrives for a file that has a section in the "Working..." state (the grey overlay set by Phase 2 / 02), the overlay is removed and the section re-renders with the new content from the patch. The 30-second timeout from Phase 2 / 02 remains as a fallback — this criterion only adds the patch-driven clearing path. Observable: send an instruction from the instruction box, have the agent write the file, the "Working..." overlay disappears and the new content appears without a manual refresh.

4. **Disconnect → re-fetch on reconnect.** When the WS connection drops (network error, ashd restart, or server-side close), the status bar transitions to show "reconnecting..." in the connection status indicator (the indicator wired by Phase 1 / 04). On reconnection, the handler:
   - Re-fetches the full project tree via `GET /projects/{id}/` (the REST endpoint from Phase 1 / 01).
   - Updates the tab's `treeRoot` from the response.
   - Clears all entries in `contentCache` whose keys belong to this project (not cross-project).
   - If a file is currently displayed, re-fetches its content via `GET /projects/{id}/file?path=...` and renders it — the cache-clear ensures a fresh load.
   - Clears "reconnecting..." from the status bar.
   No replay protocol — patches lost during the disconnection window are recovered by the full re-fetch.

5. **Background tabs receive patches silently; only active tab re-renders.** With two tabs open on the same project (both connected to `/projects/{id}/ws`), a file-change patch triggers a content-cache update for both tabs but triggers a visual re-render only in the tab whose `activeTabId` matches the store's current active tab. The background tab's cache is updated so that switching to it immediately shows current content. If the background tab is displaying the changed file, switching to it does not trigger a new fetch — the cached content is already current.

6. **No WS for non-project tabs.** Tabs that are in a pre-loaded or error state (no `treeRoot`, no successful initial REST load) do not open a WS connection. The WS is opened only after the initial tree load succeeds.

## Unit Tests

- **Patch → section-level re-render.** Mock a WS connection on an active tab. Prime `contentCache` with `".ash/goal/01.md" = "old content"`. Render `<MarkdownViewer>` with that content, resulting in a section with `data-lines="1-10"`. Send a mock WS frame `{ op: "update", path: ".ash/goal/01.md", value: "new content" }`. Assert that (a) `contentCache[".ash/goal/01.md"]` is now `"new content"`, (b) the `<section data-lines="1-10">` element's rendered HTML updates, and (c) no other `<section>` elements were re-rendered if the document had multiple sections. Guards the targeted re-render path — the key optimization that avoids re-rendering the full concatenated document.

- **"Working..." cleared by patch.** Set up a tab displaying file `".ash/goal/01.md"` with a section that has the "Working..." overlay active (the grey overlay + spinner from Phase 2 / 02). Send a WS frame `{ op: "update", path: ".ash/goal/01.md", value: "new content" }`. Assert that (a) the overlay DOM element is removed, (b) the section body renders "new content", and (c) no "No response from agent" timeout text appears (the patch preempted the 30s timeout). Guards the integration seam between Phase 2 / 02's Working state and this task's patch-driven resolution.

- **Disconnect → re-fetch full tree, cache cleared, viewer refreshed.** Open a tab with tree loaded and file `".ash/goal/01.md"` cached and displayed. Mock the WS socket to fire a `close` event. Assert the status bar shows "reconnecting...". Mock the WS to fire an `open` event (reconnect). Assert that (a) a `GET /projects/{id}/` REST call was made, (b) `contentCache` no longer contains the `".ash/goal/01.md"` key (cleared on reconnect), (c) a `GET /projects/{id}/file?path=.ash/goal/01.md` fetch was triggered for the currently displayed file, and (d) the status bar no longer shows "reconnecting...". Guards the full no-replay reconnect flow — lost patches are not replayed; the complete tree and file are re-pulled.

- **Background tab patch is silent.** Create two tabs for the same project (`tabA` active, `tabB` background). Prime both with `contentCache[".ash/goal/01.md"] = "old"`. Render `<MarkdownViewer>` in both but with `tabA` visible. Send a WS frame `{ op: "update", path: ".ash/goal/01.md", value: "new" }`. Assert that (a) `tabA`'s rendered section body shows "new", (b) `tabB`'s `contentCache[".ash/goal/01.md"]` is `"new"` (cache updated), but (c) `tabB`'s DOM did not mutate (no re-render was triggered for the background tab). Guards the per-tab render gate — background tabs should not waste cycles rendering content the user cannot see.

## Key Interfaces / Data Structures

This task extends the tab model in the plain JS store with a WS socket handle:

```
Tab = {
  id: string,
  projectPath: string,
  treeRoot: TreeNode | null,
  activeSelection: number[] | null,     // breadcrumb to selected node
  expandedPaths: Set<string>,
  wsSocket: WebSocket | null,   // added by this task — one connection per tab
}
```

**WS message shape** (received from ashd, defined by Phase 2 / 01):

```json
{
  "op": "update",
  "path": ".ash/goal/01-vision.md",
  "value": "<new file content as UTF-8 string>"
}
```

- `op` — `"update"` for file content changes. Phase 3 / 04 adds `"replace"` for execution-status patches through the same socket.
- `path` — file path relative to the project root, matching the `path` field in the Phase 1 / 01 tree JSON and the keys in `contentCache`.
- `value` — the file's complete new content (not a diff). Replaces the previous cached value in full.

**Content cache invalidation contract.** The `contentCache` (from Phase 1 / 04) gains two invalidation paths in this task:

1. **Patch-driven update** — `contentCache[patch.path] = patch.value` (replace, not invalidate — new content replaces old).
2. **Reconnect-driven clear** — all cache entries for the project are deleted before re-fetching the full tree and current file.

No TTL, no partial invalidation, no cross-project effects.

**Reconnection on disconnect:** The disconnect handler calls `GET /projects/{id}/` (the full tree endpoint from Phase 1 / 01) and, if a file is currently displayed, `GET /projects/{id}/file?path=...`. Both endpoints are already built and tested — this task only adds the trigger (WS `close` → reconnect → re-fetch).

## Not in Scope

- **The ashd WebSocket endpoint** (`/projects/{id}/ws`, file watching, JSON patch construction, broadcast) — Phase 2 / 01 (ashd file watch + WS tree updates). This task consumes that endpoint; it does not build it.
- **The "Working..." state UI** (grey overlay with spinner, 30-second timeout, "No response from agent" text) — Phase 2 / 02 (studio cooperative editing UI). This task only clears that state when a WS patch arrives for the file.
- **The instruction dispatch stub** (`console.log` payload with file path + line range) — Phase 2 / 02.
- **Execution status patches** (`op: "replace"` with paths like `/action-plan/.../status` and values like `"running"`, `"passed"`, `"failed"`) — Phase 3 / 04 (studio execution status in WS patches). The WS connection infrastructure built here is the carrier for those patches, but the status-specific patch format, tree-node icon updates, branch aggregate recomputation, and execution banner updates are separate.
- **Run buttons, status indicators** (○, ⟳, ✓, ✗ on tree nodes) — Phase 3 / 03 (studio run buttons + tree status indicators).
- **Tree status aggregation** (`[passed/total]` branch counts) — Phase 3 / 03 and Phase 3 / 04.
- **Monitor surface** (branch summary bar, task list table, per-task pipeline rows) — Phase 4 / 01 (monitor surface component).
- **Per-ash-instance telemetry WebSocket** (`/ash/{ash-id}/ws` for raw telemetry forward) — Phase 4 / 02 (telemetry WS per-task pipeline).
- **Replay or buffering of missed patches** — per Decision 1a, there is no replay protocol. Clients re-fetch the full tree via REST on reconnect. This task does not buffer, queue, or sequence-number patches for catch-up.
- **Content cache TTL or eviction** — the cache from Phase 1 / 04 remains intentionally simple. Only the two invalidation paths described above are added.
- **Authentication, resource limits, or multiplexing on WS connections** — per Decision 8, these are deferred. The task implements per-tab, per-project connections without session IDs or auth.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- None.

**Specific context:**
- Depends on 01 (ashd WS endpoint), 02 (working state), Phase 1 / 04 (content loading).
- No replay protocol on reconnect — full tree re-fetch instead.
- WS connections are per-tab, stored in the plain JS store.
- The JSON patch format is defined in 01 and extended in Phase 3 / 04.
