# 05 — Studio: tree right-click menu

**Source:** master-plan/01-core.md — Phase 2: Cooperative editing
**Depends on:** Phase 1 / 02
**Estimated size:** ~100 LOC

## Goal

Add a right-click context menu to the project tree, providing quick-access operations on tree nodes.

## Builds

- **Context menu component:** a positioned overlay triggered by right-click (`onContextMenu`) on any tree node. Appears at the cursor position. Contains menu items as a vertical list. Dismisses on click-away, Escape, or selecting an item. Single instance — right-clicking a different node moves the menu.
- **Static operations:**
  - **Copy path** — copies the node's full path (reconstructed by walking the tree from root) to the clipboard via `navigator.clipboard.writeText()`. No ashd call needed.
  - **Refresh** — triggers a re-fetch of the project tree via `GET /projects/{id}/`. Re-renders the tree component with fresh data. Useful after external file changes that haven't yet arrived via WS.
  - **Open in file manager** — sends `POST /projects/{id}/open` with `{ "path": "<reconstructed-path>" }` to ashd. ashd runs the OS file-browser equivalent (`xdg-open` on Linux, `open` on macOS, `explorer` on Windows) for the directory containing the selected file. Only shown for file/container nodes, not the root.
- **Execution stubs:** "Run" (on action-plan leaves) and "Run actors" (on containers) appear in the menu but are disabled (greyed out) until Phase 3 and Phase 5 respectively. Their presence now avoids UI layout shifts later.
- **ashd endpoint:** `POST /projects/{id}/open` accepts `{ "path": "..." }`, resolves it to an absolute path, and opens the containing directory in the OS file manager. Returns `{}` on success.

## Acceptance Criteria

1. **Right-click on a tree node** opens the context menu at the cursor position. The menu closes on click-away (clicking any blank area), pressing Escape, or selecting a menu item.
2. **Copy path** copies the reconstructed path of the right-clicked node to the clipboard. Verified by pasting into a text editor.
3. **Refresh** triggers a `GET /projects/{id}/` call to ashd and re-renders the tree with the returned data.
4. **Open in file manager** sends `POST /projects/{id}/open` with the node's path. ashd opens the file manager at the containing directory. Does not appear for the root node.
5. **Run / Run actors** menu items are present but disabled (greyed out, not clickable).
6. **Right-clicking a different node** moves the existing menu (no second menu). **Right-clicking outside the tree** does not open a menu.

## Unit Tests

- **Menu opens on right-click:** render `<ProjectTree>` with fixture data. Simulate `contextmenu` event on a file node. Assert the menu overlay is present in the DOM at the correct coordinates. Simulate Escape keypress → assert menu removed from DOM.

- **Copy path:** mock `navigator.clipboard.writeText`. Right-click a leaf node at position `[0, 0, 1]` in a tree with Goal container → single file. Select "Copy path". Assert `writeText` was called with the reconstructed path (e.g. `.ash/goal/01-vision.md`).

- **Refresh triggers re-fetch:** mock the fetch layer. Right-click any node, select "Refresh". Assert one `GET /projects/{id}/` call was made. The tree re-renders with the response data.

- **Open in file manager:** right-click a container node → menu includes "Open in file manager". Select it → assert `POST /projects/{id}/open` was called with `{ "path": "<reconstructed-path>" }`. Right-click root node → "Open in file manager" is absent.

- **Disabled stubs:** right-click an action-plan leaf → "Run" is present but has `aria-disabled="true"` and does not fire on click. Right-click a container → "Run actors" likewise disabled.

## Key Interfaces / Data Structures

- **Context menu item shape:**
  ```ts
  MenuItem = {
    label: string;          // display text
    action: () => void;     // click handler
    disabled?: boolean;     // greyed out, not clickable
  }
  ```

- **POST /projects/{id}/open request:** `{ "path": "<reconstructed-node-path>" }`
- **POST /projects/{id}/open response:** `{}` (HTTP 200)

- **Path reconstruction:** the node's full path is reconstructed by walking the tree from root to the target node, joining `name` fields with `/`. This is the same path the studio uses for `GET /projects/{id}/file?path=...` and WS patch matching.

## Not in Scope

- **Run / Run actors wiring** — these are disabled stubs. Phase 3 / 03 wires "Run"; Phase 5 wires "Run actors".
- **Sub-menus or nested menus** — the first iteration is a flat list. Sub-menus (e.g. "Run actors → brainstorming / planner / ...") are deferred.
- **Keyboard shortcut to open context menu** (Shift+F10 or Menu key) — not in this task. Right-click only.
- **The project tree component itself** — built in Phase 1 / 02. This task adds a context menu overlay on top of it.
- **The `POST /projects/{id}/open` ashd endpoint** — a trivial ~15 LOC addition. Included here because "Open in file manager" needs it; the endpoint does not warrant its own task.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- Phase 1 / 02 — studio app shell + project tree (provides the tree component this menu attaches to).

**Specific context:**
- The context menu reuses the tree's path-reconstruction logic — no new data fields needed.
- Disabled stubs for Run/Run actors prevent layout shifts when those features are added in Phase 3 and Phase 5.
- The `POST /projects/{id}/open` endpoint is included as a minor ashd addition within this task's scope (~15 LOC) since it's a thin shell around `xdg-open` / `open` / `explorer`.
