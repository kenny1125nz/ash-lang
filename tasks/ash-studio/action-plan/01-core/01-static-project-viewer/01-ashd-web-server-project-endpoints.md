# 01 — ashd: web server + project endpoints

**Source:** master-plan/01-core.md — Phase 1: Static project viewer
**Depends on:** [none]
**Estimated size:** ~230 LOC

## Goal

Build the ashd-side HTTP server that serves the PWA and exposes project endpoints.

## Builds

- HTTP server
- Serve PWA static assets (HTML, JS, CSS, WASM) from an embedded path
- `GET /projects/{id}/` — walk project directory, return tree structure as JSON (container names, file names, no content)
- `GET /projects/{id}/file?path=...` — return raw markdown file content
- `POST /projects` — accept `{ "path": "..." }`, derive the project ID from the path, validate path, return the tree with the ID. Persist the project path → ID mapping to a flat JSON file (`~/.ashd/projects.json`). If path lacks `.ash/` directory, scaffold it (create `.ash/` with goal/, design/, master-plan/, action-plan/, quality/, actors/ containers, minimal config file).
- **Project persistence:** on ashd startup, read the persisted projects file and pre-populate the in-memory project registry. `GET /projects/{id}` must work for any previously opened project without requiring a fresh `POST /projects` call. On path validation failure at startup (directory moved or deleted), skip the project — no error, it simply won't appear.
- HTTP status codes signal success or error. Success responses return the data directly as JSON. Error responses return `{ "error": "message" }` with an appropriate 4xx/5xx status.

## Acceptance Criteria

1. `curl GET /projects/{id}/` returns a tree JSON matching the project's `.ash/` directory structure: root → containers (Goal, Design, Master-plan, Action-plan, Quality, Actors) → sorted numbered `.md` files. Containers have a `children` array (empty for empty containers); file leaf nodes have only `name`. The node's path through the tree is determined by its position in the hierarchy — no redundant `path` field is stored on each node. Content is not included in tree responses.
2. `curl GET /projects/{id}/file?path=.ash/goal/01-vision.md` returns HTTP 200 with the raw markdown content as the body.
3. `curl POST /projects -d '{"path":"/tmp/empty-dir"}'` against a path lacking `.ash/` creates `.ash/goal/`, `.ash/design/`, `.ash/master-plan/`, `.ash/action-plan/`, `.ash/quality/`, `.ash/actors/` directories (each empty, no files) and a minimal config file, then returns HTTP 200 with the scaffolded tree JSON. Scaffolding is idempotent — running it against a path that already has `.ash/` returns the existing tree without side effects.
4. `curl POST /projects -d '{"path":"/nonexistent/path"}'` returns HTTP 400 with `{ "error": "path does not exist" }` — does not create directories.
5. `curl GET /projects/{id}/file?path=../../etc/passwd` returns HTTP 400 with `{ "error": "path traversal rejected" }` — content is not leaked.
6. The HTTP server serves PWA static assets (HTML, JS, CSS, WASM) from an embedded or configured path. A `curl GET /` returns the PWA's `index.html`.
7. **Project persistence across restarts:** `POST /projects` with a valid path → project opens successfully. Kill ashd and restart. `GET /projects/{id}` using the same ID returns the tree without a fresh `POST /projects`. A path that was deleted or moved since the last session is silently skipped on startup (no entry in the registry).

## Unit Tests

- **Tree walker:** Create a temp directory with `.ash/goal/01-vision.md`, `.ash/design/01-ui-ux.md`, `.ash/design/02-tech-decisions.md`. Call the tree builder function. Assert the tree has root → two containers (Goal, Design), Goal has one file, Design has two sorted files. Guards directory traversal, file enumeration, and sorting.
- **Scaffolding:** Point the scaffolding function at an empty temp directory with no `.ash/` subdirectory. Assert all six container directories are created and the returned tree has the correct empty container structure. Point it again at the same path — assert the tree is returned unchanged (no duplicate dirs, no overwrites). Guards the deterministic, minimal-footprint scaffold path.
- **File content endpoint:** Create a temp `.ash/` project with a markdown file containing known content. Call the file-serving function with a valid relative path. Assert the raw content is returned directly as the response body. Call it with a path that traverses outside `.ash/` (e.g., `../../etc/passwd`). Assert HTTP 400 is returned with an error body — content is not leaked. Guards path traversal and content fidelity.

- **Project persistence:** `POST /projects` with a valid temp project path. Kill the server process. Restart the server. `GET /projects/{id}` with the same ID → assert the tree is returned without a fresh POST. Guards that the path → ID mapping survives a restart. Also: `POST /projects` with a path, kill server, delete the directory on disk, restart server. `GET /projects/{id}` → project not found (no entry in registry). Guards graceful handling of missing directories on startup.

## Key Interfaces / Data Structures

The tree JSON shape is consumed by tasks 02 (project tree component) and 04 (tree ↔ viewer integration).

- **Project tree response** (`GET /projects/{id}/`): HTTP 200. Body is a `TreeNode` representing the project root.

```
TreeNode = {
  name: string,              // raw filename (e.g. "01-vision.md") or directory name (e.g. "Goal")
  children?: TreeNode[],     // present = container, absent = file. Empty array for empty containers.
}
```

Containers are sorted in canonical order (Goal, Design, Master-plan, Action-plan, Quality, Actors). Files are sorted numerically by prefix within each container. The node's path is positional — determined by walking the hierarchy from root, not stored redundantly on the node.

- **File content response** (`GET /projects/{id}/file?path=...`): HTTP 200, body is the raw file content as a string (not JSON-wrapped).
- **Error responses:** HTTP 4xx/5xx, body is `{ "error": "message" }`. No `ok` wrapper.
- **POST /projects payload:** `{ "path": "absolute/path/string" }`
- **POST /projects response:** HTTP 200, body is `{ "id": "<project-id>", "tree": <tree> }`. The `id` field is the project ID derived from the path — the studio uses it to construct all subsequent `/projects/{id}/...` URLs.
- `{id}` in URL paths: the project ID is a URL-safe encoding of the project's absolute filesystem path (e.g., base64url or hex-encoded). It is deterministic — the same path always produces the same ID — and stable across ashd restarts. The `POST /projects` response includes the assigned ID in its response so the studio can use it for subsequent requests. The studio treats it as an opaque string; only ashd decodes it back to a filesystem path.
- **Persistence file:** `~/.ashd/projects.json` — a flat JSON object `{ "<project-id>": "<absolute-path>" }`. Written on each successful `POST /projects`. Read once on startup. No locking, no concurrent writes — single-process ashd makes this safe.

## Not in Scope

- **WebSocket tree update endpoint** (`/projects/{id}/ws`, JSON patch file-change pushes) — Phase 2 / 01 (ashd: file watch + WS tree updates).
- **File watching / inotify** for detecting disk changes — Phase 2 / 01.
- **Execution endpoints** (`POST /projects/{id}/run`, spawn ash, track status) — Phase 3 / 01.
- **Execution state persistence** (saving run status/history to disk) — Phase 3 / 02.
- **Actor discovery / assignment support** in project responses — Phase 5 / 03.
- **The studio frontend** (React app shell, tree component, markdown viewer, integration) — Phase 1 / 02, 03, 04.


## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- None — this is the first task in the first round.

**Specific context:**
- ashd is the backend daemon. It serves the PWA and manages project state.
- Endpoint conventions carry into all subsequent ashd tasks (Phase 2 / 01, Phase 3 / 01, Phase 3 / 02).
- The persistence file (`~/.ashd/projects.json`) is a flat JSON mapping — no DB, no locking. Written on open, read on startup.
- Scaffolding logic creates the canonical `.ash/` directory layout consumed by the studio tree.
