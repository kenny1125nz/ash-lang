# 01 — ashd: web server + project endpoints

**Source:** master-plan/01-core.md — Phase 1: Static project viewer
**Depends on:** [none]
**Estimated size:** ~200 LOC

## Goal

Build the ashd-side HTTP server that serves the PWA and exposes project endpoints.

## Builds

- HTTP server
- Serve PWA static assets (HTML, JS, CSS, WASM) from an embedded path
- `GET /projects/{id}/` — walk project directory, return tree structure as JSON (container names, file names, no content)
- `GET /projects/{id}/file?path=...` — return raw markdown file content
- `POST /projects` — accept `{ "path": "..." }`, validate path, return tree. If path lacks `ash/` directory, scaffold it (create `ash/` with goal/, design/, master-plan/, action-plan/, quality/, actors/ containers, minimal config file).
- All JSON responses share a consistent envelope: `{ "ok": true, "data": ... }` or `{ "ok": false, "error": "..." }`

## Acceptance Criteria

1. `curl GET /projects/{id}/` returns a tree JSON matching the project's `ash/` directory structure: root → containers (Goal, Design, Master-plan, Action-plan, Quality, Actors) → sorted numbered `.md` files. Container `type: "container"` aggregates all files under it; each file has `type: "file"`, name, and relative path. Content is not included in tree responses.
2. `curl GET /projects/{id}/file?path=ash/goal/01-vision.md` returns `{ "ok": true, "data": "<raw markdown content>" }`.
3. `curl POST /projects -d '{"path":"/tmp/empty-dir"}'` against a path lacking `ash/` creates `ash/goal/`, `ash/design/`, `ash/master-plan/`, `ash/action-plan/`, `ash/quality/`, `ash/actors/` directories (each empty, no files) and a minimal config file, then returns the scaffolded tree. Scaffolding is idempotent — running it against a path that already has `ash/` returns the existing tree without side effects.
4. `curl POST /projects -d '{"path":"/nonexistent/path"}'` returns `{ "ok": false, "error": "..." }` — does not create directories.
5. Every response (success and error) uses the envelope `{ "ok": bool, "data": ... }` or `{ "ok": bool, "error": "..." }`. No endpoint returns bare text or a non-envelope structure.
6. The HTTP server serves PWA static assets (HTML, JS, CSS, WASM) from an embedded or configured path. A `curl GET /` returns the PWA's `index.html`.

## Unit Tests

- **Tree walker:** Create a temp directory with `ash/goal/01-vision.md`, `ash/design/01-ui-ux.md`, `ash/design/02-tech-decisions.md`. Call the tree builder function. Assert the tree has root → two containers (Goal, Design), Goal has one file, Design has two sorted files. Guards directory traversal, file enumeration, and sorting.
- **Scaffolding:** Point the scaffolding function at an empty temp directory with no `ash/` subdirectory. Assert all six container directories are created and the returned tree has the correct empty container structure. Point it again at the same path — assert the tree is returned unchanged (no duplicate dirs, no overwrites). Guards the deterministic, minimal-footprint scaffold path.
- **File content endpoint:** Create a temp `ash/` project with a markdown file containing known content. Call the file-serving function with a valid relative path. Assert the raw content is returned exactly. Call it with a path that traverses outside `ash/` (e.g., `../../etc/passwd`). Assert the request is rejected (error envelope, content not leaked). Guards path traversal and content fidelity.

## Key Interfaces / Data Structures

The tree JSON shape is consumed by tasks 02 (project tree component) and 04 (tree ↔ viewer integration).

- **Project tree response** (`GET /projects/{id}/`): a tree of nodes. Containers carry `type: "container"`, `name`, and a `children` array. Files carry `type: "file"`, `name`, and `path` (relative from project root, e.g. `ash/goal/01-vision.md`). Nodes are sorted — containers in canonical order (Goal, Design, Master-plan, Action-plan, Quality, Actors), files numerically by prefix within each container.
- **Envelope:** `{ "ok": true, "data": <tree> | <file-content-string> }` for success; `{ "ok": false, "error": "message" }` for errors.
- **POST /projects payload:** `{ "path": "absolute/path/string" }`.
- `{id}` in URL paths is a path-derived identifier. The studio treats it as an opaque string.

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
- The JSON envelope pattern (`ok`/`error`) is used by all endpoints.
- Scaffolding logic creates the canonical `ash/` directory layout consumed by the studio tree.
