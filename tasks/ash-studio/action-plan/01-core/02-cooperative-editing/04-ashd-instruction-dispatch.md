# 04 — ashd: instruction dispatch endpoint

**Source:** master-plan/01-core.md — Phase 2: Cooperative editing
**Depends on:** Phase 2 / 01, Phase 2 / 02
**Estimated size:** ~100 LOC

## Goal

Add a `POST` endpoint to ashd that receives instruction payloads from the studio's floating instruction box and dispatches them to opencode for one-shot execution. Replaces the `console.log` stub from 02 with the real agent integration.

## Builds

- `POST /projects/{id}/instruct` — accepts `{ filePath, lineRange: { start, end }, instruction }`. Validates the payload, spawns `opencode run` as a one-shot subprocess, and returns `{ ok: true }` immediately (fire-and-forget).
- **Validation:** reject with 400 if `filePath` resolves outside the project directory, `lineRange` is malformed (start > end, non-numeric), or the target file does not exist.
- **Spawning:** invokes `opencode run "<instruction>" --file <absolutePath> --dir <projectDir>`. opencode reads the file, applies changes per the instruction, and writes the modified file back to disk.
- **Integration with the cooperative editing loop:** the file watcher from 01 detects opencode's file write and pushes the updated content via WS to connected studio clients. The studio's "Working..." state from 02 resolves when the WS patch arrives (handled by 03). No callback, webhook, or polling from this endpoint — the WS push is the completion signal.
- **Error handling:** spawn failures (e.g., opencode not found on PATH) return 500. opencode runtime errors are logged server-side but not surfaced to the studio — the studio's 30s timeout from 02 handles the failure case by showing "No response from agent."

## Acceptance Criteria

1. `POST /projects/{id}/instruct` with a valid `{ filePath, lineRange, instruction }` payload returns HTTP 200 with `{ ok: true }` and spawns an `opencode run` subprocess targeting the correct file.
2. The endpoint rejects with HTTP 400 when `filePath` resolves to a location outside the project root directory.
3. The endpoint rejects with HTTP 400 when `lineRange.start > lineRange.end` or either value is non-numeric.
4. The endpoint rejects with HTTP 400 when the target file does not exist within the project directory.
5. After opencode writes changes to the file, the file watcher (01) detects the modification and pushes a WS `"update"` patch to connected studio clients — the instruction dispatch endpoint itself does not push WS messages.
6. Studio integration: replacing the `console.log` stub from 02 with a `fetch` to this endpoint completes the instruction dispatch loop (studio → ashd → opencode → disk → WS → studio).

## Unit Tests

- **Valid dispatch:** Start ashd with a temp project containing `.ash/goal/01-foo.md`. Connect a WS client. POST `{ filePath: ".ash/goal/01-foo.md", lineRange: { start: 1, end: 10 }, instruction: "fix typo" }`. Assert HTTP 200, `{ ok: true }`. Assert opencode process was spawned with `--file` pointing to the target file and `--dir` set to the project directory. Wait for opencode to write file → assert WS client receives `"update"` patch for that file.

- **Path validation — outside project:** POST with `filePath: "../outside.md"` or absolute path outside project root → assert HTTP 400, no process spawned.

- **Path validation — file not found:** POST with `filePath: ".ash/goal/nonexistent.md"` → assert HTTP 400, no process spawned.

- **Range validation — malformed:** POST with `lineRange: { start: 5, end: 2 }` → assert HTTP 400. POST with `lineRange: { start: "abc", end: 10 }` → assert HTTP 400. No process spawned in either case.

- **Spawn failure:** Simulate opencode binary missing → assert HTTP 500. Studio's timeout handles the missing WS patch.

## Key Interfaces / Data Structures

- **Endpoint:** `POST /projects/{id}/instruct`
- **Request body:**
  ```json
  {
    "filePath": ".ash/goal/01-vision.md",
    "lineRange": { "start": 12, "end": 45 },
    "instruction": "rewrite this section to be more concise"
  }
  ```
  - `filePath` — relative path from project root. Validated: must resolve within the project directory and must exist.
  - `lineRange` — 1-indexed inclusive range from the section's `data-lines` attribute (format defined by Phase 1 / 03). `start <= end`.
  - `instruction` — raw user text, passed verbatim to opencode.

- **Response (200):** `{}` (empty body — instruction is fire-and-forget)
- **Response (400):** `{ "error": "<reason>" }`
- **Response (500):** `{ "error": "agent unavailable" }`

- **Spawn command:**
  ```
  opencode run "<instruction>" --file <absolutePath> --dir <projectDir>
  ```
  - `--file` — absolute path to the target file. opencode reads this file and applies changes in-place.
  - `--dir` — project root directory. opencode runs with this as the working context.
  - `--auto` flag is deliberately omitted — the studio does not auto-approve destructive operations.

## Not in Scope

- **The floating instruction box UI** — the studio-side component, payload construction from `data-lines`, and "Working..." state are built in 02. This task provides the endpoint that 02's `fetch` call targets.
- **Studio-side `fetch` call** — replacing the `console.log` stub in the studio code with a `fetch` to this endpoint. That wiring is a trivial change within the 02 task scope (the stub exists to be replaced).
- **WebSocket push** — the file-change detection and WS broadcast are built in 01. This task relies on them but does not modify the WS infrastructure.
- **WS integration + live refresh** — studio-side WS client, patch parsing, and re-rendering are built in 03.
- **Long-lived agent sessions** — each instruction is a one-shot `opencode run` invocation. No persistent agent process, no session management, no conversation history.
- **Studio-side timeout** — the 30s "No response from agent" timeout is built in 02.
- **ash** — not involved. The dispatch goes directly from ashd to opencode.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- Phase 2 / 01 — ashd file watch + WS tree updates (provides the file-change detection and WS broadcast this task's success path depends on).
- Phase 2 / 02 — studio cooperative editing UI (defines the `InstructionPayload` shape this endpoint accepts; contains the `console.log` stub this task replaces).

**Specific context:**
- This task closes the loose end from 02 where the instruction dispatch was stubbed as `console.log`. The dispatch loop is now: studio → `POST /instruct` → ashd spawns opencode → opencode writes file → file watcher detects change → WS push → studio re-renders.
- opencode is expected to be available on `PATH`. If ashd cannot find it, the endpoint returns 500.
- The endpoint is fire-and-forget: it returns `{ ok: true }` as soon as the subprocess is spawned. The studio learns about results via the WS file-change path, not from the HTTP response.
- `opencode run` is opencode's one-shot CLI mode: it takes a message, reads the attached file(s), applies changes, and exits. No TUI, no persistent session.
