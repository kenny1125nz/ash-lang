# ash-studio — Tech Decisions

Decisions that materially shape product success, implementation complexity, or non-functional qualities. Orthogonal unless nested.

---

## 1. Studio ↔ ashd architecture

The studio delegates all backend work to **ashd**, the ash daemon. It never touches the filesystem, never spawns processes, never invokes ash directly.

```mermaid
graph LR
    Browser["Browser<br/>(PWA window)"]
    ashd["ashd<br/>(daemon + web server)"]
    ash1["ash instance"]
    ash2["ash instance"]
    Agent["Coding agent"]
    Disk["Project files<br/>(markdown on disk)"]

    Browser -- "REST + WS" --> ashd
    ashd -- "static assets + API" --> Browser
    ashd -- "spawn & manage" --> ash1
    ashd -- "spawn & manage" --> ash2
    ashd -- "read + watch" --> Disk
    ash1 -- "read/write" --> Disk
    ash2 -- "read/write" --> Disk
    Agent -- "write" --> Disk
```

**Why:** The studio stays a thin viewer/controller. ashd is the single authority on execution state, aspect metadata, file content, and task lifecycle. The studio can close and reopen without losing anything — ashd persists. It can even run on a different machine from the project files, as long as it reaches ashd.

**Designer Notes:**

> The studio will mainly interact with the ashd daemon process. It will/should not directly interact with ash instances. The studio should not have read access to the file system. Even ashd should not write to file directly — it should only listen to file changes and serve file content.

**Decision:** Studio communicates with ashd for everything: execution (run/cancel/query), file access (tree structure + on-demand content), and telemetry subscription. ashd reads and watches files but never writes — writing is done by ash instances and coding agents. ashd persists execution state and aspect metadata beyond the filesystem.

### 1a. Protocol

The protocol is split by concern: well-modeled interactions use REST, open-ended streams use WebSocket. All endpoints are rooted under a project-scoped path. No handshake. No replay protocol — if the WebSocket disconnects, the studio re-fetches the full tree via REST.

**Tree & file access:**
- `GET /projects/{id}/` — initial project tree load. Returns the full tree structure. File content is loaded on demand (same endpoint, query or sub-path TBD).
- WebSocket endpoint: partial tree updates via JSON patch. ashd pushes patches when files change or execution status updates. The studio applies patches to its in-memory tree.

**Execution / control:**
- `POST /projects/{id}/run` — run task or run actor set, determined by the request payload (path, agent, model, actor set, etc.). Rich payload covers all task info. Cancel and query use the same endpoint with different method/payload. The exact payload schema will be modeled in a later stage. Status updates are delivered as part of the tree update WebSocket, not as separate execution events.

**Telemetry:**
- WebSocket endpoint scoped per ash instance (`/ash/{ash-id}/ws`). Subscribed only when viewing an executing task's per-actor pipeline details. ashd forwards raw telemetry using the ashd-ash protocol, no transformation.

#### Endpoint paths

```
/projects/{id}/              →  REST: full project tree (GET)
/projects/{id}/ws            →  WebSocket: JSON patch updates (file changes, execution status)
/projects/{id}/run           →  REST: execution control (POST — run/cancel/query, rich payload)
/projects/{id}/instruct      →  REST: dispatch instruction to coding agent (POST)
/projects/{id}/open          →  REST: open path in OS file manager (POST)
/projects                     →  REST: open project (POST — path string, returns project tree)
/ash/{ash-id}/ws             →  WebSocket: raw telemetry forward (on demand, ashd-ash protocol)
```

```mermaid
graph LR
    Studio["ash-studio"]

    subgraph ashd
        REST["REST endpoints"]
        WS_tree["WS /projects/{id}/ws<br/>(JSON patch)"]
        WS_tele["WS /ash/{ash-id}/ws<br/>(raw forward)"]
    end

    Studio -- "GET tree / POST run" --> REST
    WS_tree -- "status + file changes" --> Studio
    WS_tele -- "AgentCall/Response/Error" --> Studio
```

**Designer Notes:**

> Protocol should not be complex. Things are either well-modeled (REST API) or open-ended (simple WebSocket events). Studio-level interactions: REST API for initial project tree load, WebSocket with JSON patch for partial tree updates on a dedicated endpoint. Execution/control: REST API aligned with current ashd-ash protocol; status updates covered as part of tree updates. Ash telemetry: dedicated WebSocket channel that forwards ashd-received data to ash-studio, activated only when user selects detail view of an executing task. No handshake needed.

### 1b. State model

**Stateless.** The studio persists nothing between sessions. On launch it queries ashd for the project tree structure (nodes, names, status). File content is loaded on demand via REST — only when the user selects a specific file in the tree, the studio fetches its content for rendering. Tabs, expansion, and scroll positions are session-only. In-memory cache during a session exists for responsiveness (fetched content is retained until invalidated by a tree update patch), but it is derived from ashd and never written to disk.

```mermaid
flowchart LR
    Disk["Project directory"]
    ashd["ashd"]
    Cache["In-memory cache<br/>(session only)"]
    UI["UI"]

    Disk -- "read + watch" --> ashd
    ashd -- "tree structure + status<br/>file content (on demand)" --> Cache
    Cache -- "render" --> UI

    style Cache fill:#f9f,stroke:#333
```

**Benefits:** No data loss risk, no migration burden, no local state to corrupt. The cost is a round-trip to ashd on launch — acceptable since project structures are shallow by design.

**Designer Notes:**

—

### 1c. Error handling

**Degrade, don't crash.** The studio has one external dependency (ashd) plus indirect coding agent interaction:

- **ashd unavailable** — all content shows "unavailable," execution controls disabled, persistent banner. Auto-reconnect.
- **Content errors** (ashd reports unreadable file) — affected node/panel shows error state; rest of tree functional.
- **Coding agent errors** — floating instruction box shows error; file untouched; user retries.
- **Rendering failures** — raw text displayed with warning banner; tree functional.

No operation causes the application to close. No state to lose.

**Designer Notes:**

—

### 1d. ashd-side state

The studio is stateless, but ashd is not. ashd must persist state beyond what the filesystem contains:

- **Execution state** — per-task status (pending, running, passed, failed), run history, actor pipeline results. This survives studio disconnect and ashd restart.
- **Aspect metadata** — per-container status values not encoded in files, e.g. Goal/Plan lifecycle state (draft, review, finalized). These are lightweight labels applied to aspect containers that the studio reads and displays.

The filesystem remains the source of truth for *content* (markdown). ashd is the source of truth for *status and metadata* (execution results, lifecycle labels). The two do not overlap.

This is a significant change to ashd — it has not previously persisted metadata beyond the scope of a single run — and it is mandatory for ash-studio to function. The specifics of what metadata ashd manages (lifecycle labels, state transitions) will be detailed in later phases once the ashd persistence mechanism is stabilized.

**Designer Notes:**

—

**Decision:** ashd persists execution state and aspect metadata. Storage mechanism is not specified here (embedded DB, flat JSON files alongside the project, etc.) — it is a ashd implementation concern. The contract with the studio is: the REST tree endpoint returns both filesystem-derived structure and ashd-persisted metadata, and the tree update WebSocket pushes patches for both.

---

## 2. Cooperative editing model

The coding agent edits markdown files directly on disk. The studio never stages changes, never holds a write lock, and never presents diffs. This eliminates OT, CRDT, diff engines, and merge resolution — an entire class of complexity.

**Designer Notes:**

> A markdown viewer with human and AI cooperation capability: human review and operation at the section level — sections and sub-sections can be selected, instructions and feedback collected with a floating box, then sent to the coding agent for adjustment. The result is reflected in the markdown view without diff/accept. Further adjustment instructions can be followed until satisfaction.

**Decision: Agent writes, viewer reflects.** The agent writes to disk. ashd detects the change (via file watch), re-reads the file, and pushes updated content to the studio. The studio re-renders inline — no diff, no accept/reject flow. The human's "accept" is implicit: if the result is good, they move on; if not, they issue another instruction and the agent edits again.

```mermaid
sequenceDiagram
    participant H as Human
    participant S as ash-studio
    participant D as ashd
    participant A as Coding agent
    participant Disk as File on disk

    S->>D: request file content
    D->>Disk: read
    Disk-->>D: markdown
    D-->>S: markdown
    S->>H: render with selectable sections

    H->>S: select section + type instruction
    S->>A: dispatch (instruction + file path + section context)
    activate A
    A->>Disk: write updated file
    deactivate A

    Disk-->>D: file change detected
    D->>Disk: read updated file
    D-->>S: push updated content
    S->>H: re-render (no diff)

    Note over H,S: iterate if needed
```

**Tradeoff:** Undesirable changes appear immediately with no undo from the studio. Accepted — the human is always in the loop, watching and iterating.

---

## 3. Delivery model

The studio is a pure web application served by ashd. No desktop shell. No Tauri. No Electron.

**Why:** The studio has no filesystem access, no process spawning, and a single interaction pattern (select → instruct → reflect). This is a web app's natural profile — the architecture already assumes a REST + WebSocket backend. Adding a desktop shell adds packaging and distribution complexity with no functional benefit.

**PWA for native feel:** The web app is packaged as a Progressive Web App, giving it an app icon, a manifest, and a service worker for offline caching (ashd-unavailable banner still shown). Running via Chrome/Edge `--app` mode is a minor experience improvement — it launches as a standalone window without browser chrome — but is not required for the product to function.

**Deployment:** ashd serves the studio's static assets (HTML, JS, CSS, WASM) from a known path. The user opens `http://localhost:<PORT>` or launches via a shortcut that invokes `chrome --app=http://localhost:<PORT>`. No install step. The studio is always the version bundled with ashd — no version skew.

**Designer Notes:**

> Given the need for rich presentation with less complex user operations (all editing follows one pattern), and no need for direct file access, a pure web app backed by ashd is viable. This contradicts typical coding IDEs, but the use case is different. One main challenge we face is delivery of binary files — it is in the backlog to migrate the backend from Rust to Node.js. A web app avoids binary distribution entirely. `--app` mode is a minor experience improvement, not critical.

**Decision:** Web app served by ashd, packaged as PWA. No desktop shell. Binary delivery is avoided entirely — the studio is a URL, always the version bundled with ashd.

---

## 4. Frontend framework

**Why:** Coding agents will do the actual coding. The primary concern is codebase stability and portability — the cost of changing frameworks later must be minimal. The framework should be used as a rendering layer, not a structural dependency. Custom components are the design and would need rewriting under any framework; that is not the migration concern. The real lock-in comes from two things: third-party layout primitives that replace native HTML/CSS, and hooks/deep state woven into every component.

**Designer Notes:**

> Want minimal framework dependency while still using a framework. The codebase should use native HTML/CSS/JS terms as much as possible — avoid defining a whole vocabulary of custom tags where every single line depends on the framework. Ultimately the cost of shifting from one framework to another should be minimal. Third-party component tags for layouts and presentation are the real concern; dedicated-purpose third-party components are fine — they serve a need and are swappable. The main concern is state management and hooks.

**Decision:** React. JSX for rendering, props for data flow. The codebase avoids two lock-in patterns:

1. **No third-party layout primitives** — no `<Grid>`, `<Box>`, `<Stack>` from MUI/Chakra/etc. Layout uses plain CSS (flexbox, grid) on native HTML elements. Layout primitives replace the web platform; avoiding them means layout survives a framework change.

2. **Hooks only at the root** — state management is not React's concern. The app uses a plain JavaScript store outside React: components receive data via props from the root, communicate upwards via plain callbacks (`onRun`, `onSelect`). The store emits change events; a single `useEffect` at the root subscribes, a single `useState` holds the current snapshot. Components below the root are pure functions — `props in, JSX out` — with zero hooks and zero local state.

React is used for one thing: rendering JSX. The two hooks at the root are the only framework-specific code that needs migrating if React is replaced.

---

## 5. Markdown rendering

**Why:** Section identification is the mechanism that enables cooperative editing. The viewer must render GFM faithfully, expose sections as selectable regions, link each section to the source file's line numbers, and handle code blocks — including mermaid charts — with syntax highlighting. RAM usage must be considered since a container concatenates multiple files.

**Designer Notes:**

> `##` based markdown parsing avoids the complexity of a full AST — headings naturally form a tree. Line numbers from the raw file must be linked to sections in the section tree, which are required for instructing the AI agent. A third-party markdown rendering library can be used to render each section, with carefully managed section layout. RAM usage must be considered. Code blocks and syntax highlighting must be supported, including mermaid charts.

**Decision:**

1. **Section tree (custom parser)** — headings (`##`, `###`, etc.) are parsed into a lightweight tree structure. Each node carries: heading text, heading level, start/end line numbers in the source file, and child sections. No full markdown AST — headings alone define the section tree. This is the structure behind section selection and concatenation — purely frontend logic for presenting markdown.

2. **Line number anchoring** — every section node maps to an exact line range in the raw source file. When the user selects a section and sends an instruction, the instruction to the coding agent includes the file path and line range — the agent knows precisely which lines to operate on.

3. **Section-by-section rendering** — a third-party markdown library (e.g. `markdown-it` or `marked`) renders each section's body to HTML individually. Sections are laid out sequentially in the DOM with dividers between them. This avoids re-rendering the entire concatenated document when one section changes. Only the affected section's HTML is regenerated. A section's body is bounded by its heading and the next heading of equal or higher level — after extraction, the rendering library sees a standalone markdown fragment.

4. **Code blocks** — fenced code blocks use a syntax highlighter (e.g. `highlight.js` or `shiki`). Mermaid code blocks are detected by language tag (` ```mermaid `) and rendered to SVG client-side using the mermaid library, then inlined into the section. Syntax highlighting and mermaid rendering run only for the section's body, keeping per-section render cost bounded.

---

## 6. Actor management

**Why:** Actors are pipeline steps that operate over aspect containers. Different aspects need different actors. Organizing them by purpose rather than by target container makes the library discoverable and reusable — a refinement actor for goals might also apply to designs.

**Designer Notes:**

> Actors should be managed as a separate category in ash-studio. Under the Actors tree, multiple sets of actors are managed, organized in layers by purpose and category. The `--actors` directory contains a single set of actors (possibly hierarchical) for one container. Inline actor folders inside aspect containers are only used for exception cases.

**Decision:** Actors are organized as a category tree under the top-level Actors node. Direct children are named actor sets — e.g. `brainstorming/`, `planner/`, `implementation/`, `quality/`. Sets can contain nested sub-sets (e.g. `planner/master_planning/`, `planner/task_refining/`). Within each set or sub-set, numbered markdown files define the actors.

```
Actors/
  brainstorming/
    01-assess.md
    02-expand.md
  planner/
    master_planning/
      01-validate.md
      02-optimize.md
    task_refining/
      01-assess.md
      02-rework.md
  implementation/
    01-review.md
    02-test.md
  quality/
    01-functional.md
    02-performance.md
```

This structure is the studio's actor library — multiple named sets, organized in layers by purpose and category. By contrast, ash's `--actors` directory contains a single set of actors for one container (possibly hierarchical). Mapping from the studio's multi-set library to the single-set format ash expects per container is a backend (ashd) concern. Config-based assignment (which set applies to which aspect container) is deferred — format depends on where other project configuration lives. Per-container `actors/` subdirectories remain for inline exception overrides only.

---

## 8. Tab isolation model

**Why:** The UI/UX describes multi-project tabs as independent workspaces, each with its own tree state, selection, and scroll position. The protocol design (1a) uses REST for initial load and WebSocket for updates — the question is whether each tab gets its own connection, and what that means for ashd.

**Designer Notes:**

> The URL routing scheme and session model were implicit in earlier discussions — this decision makes them explicit and pinned down. The project-scoped path convention and the principle of path-as-namespace (no session IDs in payload) came from the AI coding assistant.

**Decision:** Each tab establishes its own REST + WebSocket session with ashd. Endpoints are project-scoped by URL path — no session IDs, no multiplexing (see Endpoint paths in 1a for the convention). The telemetry WebSocket endpoint is scoped per ash instance, not per project — a tab subscribes to the instance running its viewed task. Opening a tab performs an initial tree load via REST and opens a WebSocket for tree updates. Switching tabs does not tear down the prior tab's connections — background tabs receive updates silently. Closing a tab closes both connections. ashd distinguishes connections by URL path + socket handle. Further refinement (authentication, resource limits) is deferred.

---

## 9. Project creation workflow

**Why:** The UI/UX shows a "Projects" entry and a "+" button for opening new projects. The studio has no filesystem access, so project opening must go through ashd. New projects may not yet have the expected directory structure — the studio needs a path to bootstrap them.

**Designer Notes:**

> When the user clicks "+", a text input box lets them paste a path string (professional users can copy/paste paths easily). The server validates and loads the target path. The target path might not contain expected ash-studio folders and files — the scaffolding is coded logic (a few folders, deterministic) to avoid complexity, kept to minimal footprint so it can be easily replaced in the future. The files live under `.ash/` at the project root — dot-prefixed to avoid name clashing with actual project/codebase folders. While `.xxx` directories are typically hidden, these are ash-specific artifacts stored alongside the project; they may be git-tracked or gitignored depending on project needs.

**Decision:** Project opening flow:

1. User clicks "+" → a text input collects a filesystem path string from the user (no file dialog, no upload).
2. Studio sends `POST /projects` with `{ "path": "/home/user/my-project" }` to ashd.
3. ashd validates the path and loads the project tree. If the path contains expected containers (goal/, design/, etc.), the project opens immediately.
4. If the path lacks the expected structure, ashd reports back with a prompt. The studio asks the user for confirmation, then ashd creates a `.ash/` directory at the project root containing the aspect containers and an initial configuration file.

Scaffolding is coded logic within ashd — creating a handful of directories is deterministic and should be instantaneous. The implementation is kept to minimal footprint (a single function, no framework, no abstraction layer) so it can be replaced by an actor-based approach in the future with no refactoring penalty.

The `.ash/` naming is deliberate — the dot-prefix prevents clashes with user project folders that might be named `ash`. The artifacts are ash-specific and stored alongside the project; they may be git-tracked or gitignored depending on project preferences.

---

## 10. Quality framework architecture

**Why:** The vision references quality assessment dimensions and the UI/UX defers a quality dashboard to Envisioned. The architecture of quality assessment — actors produce structured results, ashd stores scores, studio renders — is an end-to-end concern spanning both systems.

**Designer Notes:**

—

**Decision:** Marked for future. The architecture of quality assessment will be designed once the core studio (tree, markdown viewer, monitor surface, actor management) is functional and real data shapes are known. No decision is made now beyond: quality assessment actors produce structured output, and ashd serves it to the studio through the same REST + WebSocket model.

---

## 11. Non-functional stance

To be decided before first release:

- **Accessibility:** keyboard navigation per UI/UX design. Screen reader support evaluated once frontend framework is selected.
- **Performance:** tree handles ~500 nodes without virtualization. Markdown rendering under 100ms for ~10KB documents.
- **Platform:** any modern browser. PWA `--app` mode tested on Chrome and Edge. ashd runs on Linux; the studio can be accessed from any OS on the same network.
- **Testing:** frontend is a web app — standard browser testing tools apply (Playwright, Cypress). ashd backend uses its existing test infrastructure.
