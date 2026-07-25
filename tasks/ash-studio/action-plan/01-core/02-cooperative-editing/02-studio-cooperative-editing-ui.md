# 02 — Studio: cooperative editing UI

**Source:** master-plan/01-core.md — Phase 2: Cooperative editing
**Depends on:** Phase 1 / 03, Phase 1 / 04
**Estimated size:** ~200 LOC

## Goal

Add the floating instruction box and instruction dispatch to the markdown viewer.

## Builds

- **Floating instruction box:** React component rendered as a positioned overlay. Appears attached to the selected section's heading when a section is selected (Phase 1 already handles selection). Contains a text `<input>` and a "Send" button. Enter key or button click triggers send. Disappears on Escape or clicking elsewhere (deselect).
- **Instruction payload:** on send, constructs `{ filePath, lineRange: { start, end }, instruction }`. `filePath` is received as a prop from the caller (Phase 1 / 04 provides the currently viewed file path). `lineRange` is parsed from the selected section's `data-lines` attribute. `instruction` is the user's input text. Dispatches to the coding agent.
- **Coding agent dispatch:** initially a `console.log` stub with the payload — the actual agent integration mechanism is external to the studio. The studio sends the payload and expects the agent to write the file to disk.
- **"Working..." state:** after dispatch, the section shows a brief "Working..." indicator (grey overlay with spinner). Clears when a WS file-change event arrives for that file (03), or times out after 30 seconds with a "no response" message.

## Tests

- Select section → floating box appears
- Type instruction + Enter → box disappears, "Working..." shown
- Timeout → "no response"
- Deselect without sending → box disappears, no dispatch

## Acceptance Criteria

- **Floating box placement:** clicking a section heading renders the instruction box as a positioned overlay attached to that section's heading element. The box contains a visible `<input type="text">` and a "Send" button. Clicking a different section moves the box; the box does not reappear on re-select after dismissal except by a new click.
- **Instruction dispatch:** pressing Enter or clicking Send constructs a payload from (a) the file path currently loaded in the viewer, (b) the `data-lines` attribute of the selected `<section>`, and (c) the input text. The dispatched payload is logged via `console.log` with all three fields present. After dispatch, the input clears, the box disappears, and the selected section retains its highlight but is no longer in edit mode.
- **"Working..." indicator:** immediately after dispatch, the selected section shows a grey semi-transparent overlay with a spinner. The overlay covers the section body only (not adjacent sections). The behavior of clearing this state is handled by 03 (WS file-change event). For this task alone, a visible 30-second timeout transitions the overlay to red text reading "No response from agent."
- **Dismissal without dispatch:** pressing Escape or clicking outside the selected section (anywhere in the content panel) dismisses the box without dispatching. The section remains selected (highlight persists). The input is discarded. No `console.log` call is made.

## Key Interfaces / Data Structures

The coding agent dispatch stub produces this payload shape. The coding agent consumes it — no studio task depends on this shape:

```ts
InstructionPayload = {
  filePath: string;           // the path of the currently viewed file
  lineRange: { start: number; end: number };  // from section's data-lines, 1-indexed
  instruction: string;        // raw input text, no transformation
}
```

The dispatch function signature expected by this task:

```ts
dispatchInstruction: (payload: InstructionPayload) => void
```

In this task, `dispatchInstruction` is a `console.log` stub. The real dispatch mechanism is external to the studio — an agent process reads the file, writes changes to disk, and ashd pushes updates via WebSocket (Phase 2 / 03).

The `data-lines` attribute format (`"start-end"`, e.g. `"12-45"`) is defined by the markdown viewer in Phase 1 / 03. This task reads that attribute — it does not define its format.

## Not in Scope

- **WebSocket file-watch endpoint:** This task does not build the ashd side that watches files and pushes patches. That is Phase 2 / 01 (ashd file watch + WS tree updates).
- **Live refresh on WS patch:** This task only shows a "Working..." state and wires a 30s timeout. Clearing that state when a WS file-change event arrives, re-rendering affected sections, and re-fetching on disconnect are all Phase 2 / 03 (WS integration + live refresh).
- **The coding agent itself:** This task does not invoke or implement the coding agent. The dispatch is a `console.log` stub. The real agent is an external process that the studio never directly invokes — it writes files to disk independently.
- **Section selection mechanics:** Section highlighting, `data-lines` attributes, parent/sub-section scoping, and the `onSectionSelect` callback are already provided by Phase 1 / 03 (markdown viewer). This task consumes those — it does not modify them.
- **Content loading:** Determining the `filePath` for the currently viewed file is the responsibility of Phase 1 / 04 (tree ↔ viewer integration). This task receives it as a prop or context value.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- None.

**Specific context:**
- Depends on Phase 1 / 03 (section selection with `data-lines`) and Phase 1 / 04 (content loading context).
- Develops against mock WS events until 03.
- The coding agent dispatch stub sends `{ filePath, lineRange, instruction }` — the actual agent is invoked externally.
- "Working..." state resolution is wired to 03 WS events.
