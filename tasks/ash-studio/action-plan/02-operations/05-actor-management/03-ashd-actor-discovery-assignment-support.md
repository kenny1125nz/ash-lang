# 03 — ashd: actor discovery + assignment support

**Source:** master-plan/02-operations.md — Phase 5: Actor management
**Depends on:** Phase 1 / 01 (tree endpoint)
**Estimated size:** ~200 LOC

## Goal

Extend ashd project responses to include actor data and serve assignment configuration.

## Builds

- `GET /projects/{id}/` includes `actors/` directory tree. Actor file frontmatter parsed as node metadata.
- `GET /projects/{id}/assignments` serves assignment configuration.

## Acceptance Criteria

1. **Actors container appears in tree response as last child.** Given a project with an `ash/actors/` directory containing named sets (e.g. `brainstorming/`, `planner/`), sub-sets (e.g. `planner/master_planning/`), and numbered `.md` actor files, `GET /projects/{id}/` returns a top-level `Actors` container node after Quality in the canonical order (Goal, Design, Master-plan, Action-plan, Quality, Actors). The Actors container has the full recursive set → sub-set → file hierarchy. Each set/sub-set is a `type: "container"` node; each actor `.md` file is a `type: "file"` node. The structure matches the directory — no flattening, no truncation.

2. **Actor file nodes carry parsed frontmatter as `metadata`.** Each `type: "file"` node under the Actors container includes a `metadata` object with fields extracted from the file's YAML frontmatter. Fields follow the `ActorFrontmatter` struct from `ash/src/runtime/actor.rs`: `model`, `agent`, `role` (each optional strings), and `read` (array of strings). A file with `---\nagent: opencode\nmodel: sonnet\n---\n# Body` produces `metadata: { "agent": "opencode", "model": "sonnet" }` — only present fields appear. A file with no frontmatter produces `metadata: {}`. A file with malformed or partial frontmatter parses what it can — no 500 errors from invalid YAML.

3. **`GET /projects/{id}/assignments` returns the assignments placeholder file.** If `ash/.assignments.json` exists, the endpoint returns its contents as `{ "ok": true, "data": <AssignmentMap> }` — a flat object keyed by ashd-relative actor path with string-array values of assigned container names. If the file does not exist, the endpoint returns `{ "ok": true, "data": {} }` — an empty object, not an error. The endpoint is a transparent file read; it does not validate actor paths or container names.

4. **No Actors node when directory is absent.** A project without `ash/actors/` produces a tree response identical to Phase 1 / 01 — all other containers (Goal, Design, etc.) render normally. No `"Actors"` container node appears. No empty `metadata` field appears on any file node outside the actors tree.

## Unit Tests

- **Recursive actor set nesting → tree structure.** Create a temp directory at `{root}/ash/actors/` with `brainstorming/01-assess.md`, `planner/master_planning/01-validate.md`, and `implementation/01-review.md`. Each `.md` file contains minimal content (one heading line, no frontmatter). Call the tree builder. Assert the Actors container has three top-level children: `brainstorming` (container with one file), `planner` (container with one sub-container `master_planning`, which itself has one file), and `implementation` (container with one file). Assert file nodes have `type: "file"` and `metadata: {}`. Guards arbitrary nesting depth for actor sets — the distinguishing structural concern vs. the flat container/file nesting from Phase 1 / 01.

- **Frontmatter parsing → metadata fidelity.** Create an actor file at `ash/actors/quality/01-assess.md` with frontmatter `---\nagent: opencode\nmodel: gpt-4\nrole: reviewer\nread: Goal, Design\n---\n# Assess quality`. Call the tree builder. Assert the file node's `metadata` equals `{ "agent": "opencode", "model": "gpt-4", "role": "reviewer", "read": ["Goal", "Design"] }`. Create a second actor file with only `---\nagent: claude\n---\n# Minimal`. Assert metadata is `{ "agent": "claude" }` — only the present field. Create a third file with no frontmatter (plain markdown). Assert metadata is `{}`. Create a fourth file with `---\nagent: foo\nmodel: \n---\n` (empty value). Assert metadata is `{ "agent": "foo" }` — empty values are omitted, not stored as `null`. Guards permissive, field-optional parsing that matches the `ActorFrontmatter` struct's semantics from `ash/src/runtime/actor.rs`.

- **Assignments file: exists → returned, absent → empty object.** Write `{"actors/brainstorming/01-assess.md": ["Goal", "Design"]}` to `{root}/ash/.assignments.json`. Call the assignments endpoint handler → response body is `{ "ok": true, "data": {"actors/brainstorming/01-assess.md": ["Goal", "Design"]} }`. Delete the file. Call again → response body is `{ "ok": true, "data": {} }`. Guards transparent file-read behavior with graceful empty ↔ absent handling.

- **No regression on Phase 1 / 01 tree shape.** Create a temp project with only `ash/goal/01-vision.md` and `ash/design/01-ui-ux.md` (no `actors/` directory). Call the tree builder. Assert the response matches the Phase 1 / 01 shape exactly: root → two containers in correct order, each with their files, no `"Actors"` node, no `metadata` field on any non-actor file node. Guards that actor support is additive and does not alter the existing tree contract consumed by tasks 02 and 04.

## Key Interfaces / Data Structures

### TreeNode with actor metadata

Extends the Phase 1 / 01 `TreeNode`. File nodes under the `actors/` directory carry an additional field:

```json
{
  "type": "file",
  "name": "assess",
  "path": "ash/actors/quality/01-assess.md",
  "metadata": {
    "model": "gpt-4",
    "agent": "opencode",
    "role": "reviewer",
    "read": ["Goal", "Design"]
  }
}
```

- `metadata` is always present on actor file nodes (`{}` when the file has no frontmatter or no parsable fields).
- `metadata` is **absent** from all non-actor file nodes (Goal files, Design files, etc.) and from all container nodes.
- Fields mirror `ActorFrontmatter` (`ash/src/runtime/actor.rs:4-10`): `model` (string | absent), `agent` (string | absent), `role` (string | absent), `read` (string[] | absent). Only fields with non-empty values in the frontmatter appear.
- The `read` field's comma-separated YAML value is parsed into a string array (same behavior as `ash/src/runtime/actor.rs:89`).
- Downstream tasks: Phase 5 / 01 renders the actor tree; Phase 5 / 02 displays agent/model in the management panel.

### `GET /projects/{id}/assignments` response

```
GET /projects/{id}/assignments
→ { "ok": true, "data": { "actors/brainstorming/01-assess.md": ["Goal", "Design"] } }
```

```
GET /projects/{id}/assignments  (file absent)
→ { "ok": true, "data": {} }
```

- The response envelope follows Phase 1 / 01 conventions (`{ "ok": true, "data": ... }`).
- `data` is always an object — never `null` or absent.
- The data shape is `{ [actorPath: string]: string[] }` where `actorPath` is relative to the project root (e.g. `actors/brainstorming/01-assess.md`) and values are ordered container name arrays.
- Downstream task: Phase 5 / 02 reads this endpoint to prime the assignment dropdown.

### Actor file frontmatter schema

All fields optional, all values strings (except `read` which is comma-separated in YAML → string[]):

| Field | Type | Example |
|---|---|---|
| `model` | string | `gpt-4`, `sonnet` |
| `agent` | string | `opencode`, `claude` |
| `role` | string | `reviewer` |
| `read` | string[] | `Goal, Design` → `["Goal", "Design"]` |

The parsing must tolerate: missing `---` delimiters, empty values, unknown frontmatter keys (ignored), trailing commas in `read`. The reference implementation is `ash/src/runtime/actor.rs:62-96` (`parse_actor_frontmatter_lines`).

## Not in Scope

- **Studio-side actor tree rendering** (the `<ProjectTree>` component consuming the Actors container and rendering the set/sub-set/file hierarchy) — Phase 5 / 01 (actors tree + actor set structure).
- **Actor management panel** (flat actor list, add/remove toolbar, assignment multi-select dropdown, container tags) — Phase 5 / 02 (actor management panel + editing).
- **Write endpoint for assignment configuration** (the Phase 5 / 02 UI attempts `POST`/`PUT` writes to the placeholder file but no endpoint exists yet; this task only implements `GET`) — not yet planned; noted as a GAP in Phase 5 / 02.
- **Actor file creation/deletion endpoints** (`POST /projects/{id}/actors`, `DELETE /projects/{id}/actors/{path}`) — not yet planned. The add/remove toolbar in Phase 5 / 02 uses `console.log` stubs.
- **Per-container `actors/` override semantics** (whether inline `actors/` directories inside Goal/Design/etc. replace or supplement the global assignment) — documented as a known unknown in the master plan and design docs. The tree walk includes per-container `actors/` as regular sub-directories (same as any other directory); override behavior is not implemented.
- **Actor execution** (spawning ash with actor sets, binding actors to task runs, actor pipeline lifecycle) — Phase 3 (execution infrastructure). This task only serves actor metadata for display and assignment.
- **Frontmatter validation** — ashd parses what it can and passes it through. Invalid YAML, unknown keys, and unexpected values are tolerated. The ash runtime (`ash/src/runtime/actor.rs`) validates frontmatter at execution time; ashd is not the validator.
- **The HTTP server itself**, request routing, the JSON envelope pattern, scaffolding — Phase 1 / 01 (ashd: web server + project endpoints).
- **WebSocket tree update patches** (pushing actor tree changes when actor files are added/removed) — Phase 2 / 01 (ashd: file watch + WS tree updates). This task adds actor data to the REST tree response; WS patches follow the same pattern already established for other containers.
- **Quality container data** (quality framework dimensions, scores, trends) — Phase 6 (03-quality-and-polish, deferred).

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- `01-core/` — static viewer, cooperative editing, and execution infrastructure

**Specific context:**
- Extends the tree endpoint from Phase 1 / 01 to include the `actors/` directory.
- Actor markdown files use frontmatter (YAML) for metadata — parsed server-side and included in the tree JSON as node metadata.
- The `/projects/{id}/assignments` endpoint serves assignment configuration from `ash/.assignments.json` as a flat `{ [actorPath: string]: string[] }` map. The shape is a placeholder — the final config format depends on where other project configuration lives (see design/02-tech-decisions.md section 6).
