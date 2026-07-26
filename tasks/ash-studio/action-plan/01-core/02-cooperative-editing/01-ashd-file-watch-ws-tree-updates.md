# 01 — ashd: file watch + WS tree updates

**Source:** master-plan/01-core.md — Phase 2: Cooperative editing
**Depends on:** Phase 1 / 01
**Estimated size:** ~300 LOC

## Goal

Add the WebSocket tree update endpoint and filesystem watching to ashd.

## Builds

- `/projects/{id}/ws` WebSocket endpoint. On connect, ashd begins watching the project directory for changes.
- Filesystem watcher (inotify on Linux, polling fallback) detects file writes, creates, renames, and deletes within the project directory.
- **Content changes:** on file write, read the updated file, push an `"update"` patch with the new content.
- **Tree-structure changes:** on file/directory create, rename, or delete, push a `"tree"` patch describing the structural mutation (node added, removed, or moved). No file content is read — the patch only describes the tree change so the studio can update its in-memory tree cache without a full re-fetch.
- Execution status changes (Phase 3) will also flow through this endpoint — the infrastructure is built here, the status patch format is defined in Phase 3 / 04.
- Client disconnect: stop pushing to that socket.

## Acceptance Criteria

1. Connecting to `ws://<ashd>/projects/{id}/ws` establishes a persistent WebSocket connection that stays open until the client disconnects (standard WebSocket close, no custom protocol timeout).
2. Writing or modifying any file inside the project directory causes all connected WS clients to receive a JSON text frame with `"op": "update"`, `"path"` (relative path), and `"value"` (new file content as UTF-8 string) — exactly as today, one patch per file write.
3. Creating a new file or directory inside the project directory causes all connected WS clients to receive a `"tree"` patch with `"action": "create"`, `"path"` (the new node's relative path), and `"node"` (the TreeNode object matching Phase 1 / 01 shape — `name` only for files, `name` + `children` for containers).
4. Renaming or moving a file/directory within the project directory causes all connected WS clients to receive a `"tree"` patch with `"action": "rename"`, `"path"` (original path), and `"newPath"` (after rename).
5. Deleting a file or directory within the project directory causes all connected WS clients to receive a `"tree"` patch with `"action": "delete"` and `"path"` (the removed node's relative path).
6. Modifying a file outside the project directory (e.g., `/tmp/other.md`) produces no WS message on any client.
7. When two or more clients are connected to the same `/projects/{id}/ws`, a single file change delivers the patch to every client — broadcast, not round-robin.
8. When the last client for a project disconnects, the filesystem watcher for that project stops (no orphaned inotify handles or polling loops).
9. The WebSocket endpoint is integrated into the HTTP server built in Phase 1 / 01 — it upgrades from the same server and uses the same `{id}` path parameter conventions.

## Unit Tests

- **End-to-end file change → WS message:** Create a temp project directory with `.ash/goal/01-foo.md` containing `"original"`. Start the ashd HTTP server, register the project, connect a WS client to `/projects/{id}/ws`. Overwrite the file with `"updated"`. Assert the WS client receives exactly one text frame; parse as JSON; assert `op: "update"`, `path: ".ash/goal/01-foo.md"`, and `value: "updated"`. Guards the full inotify → read → serialize → push pipeline.

- **Watcher scope:** Same setup. Write a file outside the project directory. Assert no WS message arrives within a 2-second window. Guards that the watcher scopes changes to the project root, not the whole filesystem.

- **Broadcast semantics:** Connect three WS clients to the same project. Modify a watched file. Assert all three clients receive the patch with the same content. Guards against accidental round-robin or single-consumer routing.

- **Disconnect cleanup:** Connect a WS client, verify the watcher is active (a file change produces a message). Disconnect the client. Assert that after disconnect, a subsequent file change produces no messages sent to the now-closed socket. Guards against sender-task leaks after client disconnect.

- **Tree-structure: create:** Create a new file `.ash/goal/02-new.md` inside the project directory. Assert WS client receives a `"tree"` patch with `"action": "create"`, `"path": ".ash/goal/02-new.md"`, and `"node"` containing `{ "name": "02-new.md" }`. Guards that file creation triggers a structural patch, not a content-update patch.

- **Tree-structure: create directory:** Create a directory `.ash/design/` inside the project directory. Assert WS client receives a `"tree"` patch with `"action": "create"`, `"path": ".ash/design/"`, and `"node"` containing `"children": []`. Guards that directory creation is tracked.

- **Tree-structure: rename:** Rename `.ash/goal/01-foo.md` to `.ash/goal/01-bar.md`. Assert WS client receives a `"tree"` patch with `"action": "rename"`, `"path": ".ash/goal/01-foo.md"`, `"newPath": ".ash/goal/01-bar.md"`. Guards that rename sends both old and new paths.

- **Tree-structure: delete:** Delete `.ash/goal/01-foo.md`. Assert WS client receives a `"tree"` patch with `"action": "delete"`, `"path": ".ash/goal/01-foo.md"`. Guards that deletion triggers a structural patch.

- **Tree-structure: outside project:** Create/rename/delete a file outside the project directory. Assert no WS message arrives. Guards that tree-structure watcher scope matches content watcher scope.

## Key Interfaces / Data Structures

The JSON patch format defined here is consumed by Phase 2 / 03 (studio WS integration) and extended by Phase 3 / 04 (execution status patches).

- **WebSocket endpoint:** `ws://<ashd>/projects/{id}/ws`
- **File-change JSON patch** (text frame over WebSocket, one per file write):
  ```json
  {
    "op": "update",
    "path": ".ash/goal/01-vision.md",
    "value": "<new file content as UTF-8 string>"
  }
  ```
  - `op` — `"update"` for file content changes (Phase 3 / 04 adds `"replace"` for tree-node status updates).
  - `path` — file path relative to the project root. Used by the studio to match patches to the correct tree node by reconstructing node paths from the tree hierarchy.
  - `value` — the file's full new content. Always the complete file, not a diff.

- **Tree-structure JSON patch** (text frame over WebSocket, one per create/rename/delete):
  ```json
  {
    "op": "tree",
    "action": "create",
    "path": ".ash/goal/02-new.md",
    "node": { "name": "02-new.md" }
  }
  ```
  - `op` — `"tree"` for structural mutations.
  - `action` — `"create"`, `"rename"`, or `"delete"`.
  - `path` — node's relative path. For `"rename"`, this is the old path.
  - `node` — present on `"create"` only. A tree-node object matching the shape returned by `GET /projects/{id}` (Phase 1 / 01).
  - `newPath` — present on `"rename"` only. The node's new relative path after rename.
  - No `node` or `newPath` on `"delete"` — only `path`.
- **WS connection model:** multiple connections accepted per project (one per studio tab, per Decision 8). All messages are broadcast to every connected client for that project. No multiplexing, no session IDs, no replay — clients re-fetch the full tree via REST on reconnect (per Decision 1a).

## Not in Scope

- **Studio-side WebSocket client** (connect, parse patches, re-render) — Phase 2 / 03 (studio WS integration + live refresh).
- **"Working..." state resolution** (clearing the working indicator shown by the instruction box) — Phase 2 / 03.
- **Execution status patches** (`op: "replace"` with task states like `"running"`, `"passed"`, `"failed"`) — Phase 3 / 04 (studio execution status in WS patches). The WS endpoint and broadcast infrastructure built here is the carrier; the status-specific patch format and push logic are separate.
- **Execution endpoints** (`POST /projects/{id}/run`, ash subprocess spawning) — Phase 3 / 01.
- **Reconnection protocol, replay, or buffering** — by Decision 1a, there is no replay; clients re-fetch the full tree via REST on reconnect. This task does not buffer patches for catch-up.
- **The HTTP server, REST endpoints, or project tree data model** — Phase 1 / 01 (ashd web server + project endpoints).

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- Phase 1 — static project viewer (provides the HTTP server, REST endpoints, and tree JSON shape this task integrates with).

**Specific context:**
- Depends on Phase 1 / 01 (web server infrastructure).
- WS patch format is extended in Phase 3 / 04 for execution status.
- JSON patch structure uses `"op"` to discriminate: `"update"` for content changes, `"tree"` for structural mutations (create/rename/delete), and later `"replace"` for status changes.
- Tree-structure patches (`"op": "tree"`) enable the studio to maintain its in-memory tree cache without a full re-fetch on every file-system mutation. This is critical for the cooperative editing and execution phases where opencode, ash, or the user may create/rename/delete files.
- inotify is Linux-only; polling fallback for other platforms.
