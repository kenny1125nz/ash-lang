# 03 — Studio: markdown viewer

**Source:** master-plan/01-core.md — Phase 1: Static project viewer
**Depends on:** [none — develops against fixture markdown files]
**Estimated size:** ~350 LOC

## Goal

Build the markdown rendering pipeline: section parser, markdown-it renderer, section selection, code block handling.

## Builds

- **Section parser:** pure function that takes raw markdown string, returns a section tree — each node has heading text, heading level, start/end line numbers, body text (between this heading and next heading of equal or higher level). Walks line-by-line, tracks heading hierarchy. No full markdown AST — headings alone define the tree.
- **markdown-it integration:** configure `markdown-it` with GFM tables, task lists. `highlight.js` for syntax highlighting on fenced code blocks. Mermaid ` ```mermaid ` blocks detected by language tag, rendered client-side to SVG via mermaid library, inlined.
- **Section-by-section renderer:** React component. Accepts section tree and raw markdown. Renders each section as a `<section data-heading="..." data-lines="X-Y">` block with a heading element and rendered body HTML. Sections separated by visual dividers. On content update, only re-renders changed sections.
- **Section selection:** click heading area → add `data-selected` attribute → CSS highlight. Click elsewhere or Escape → remove selection. Parent sections implicitly include sub-sections in selection scope. Sub-section selection is scoped to that sub-section.
- **Line number anchoring:** each section node's `data-lines` attribute stores the source line range. Exposed via callback for the instruction dispatch (Phase 2).

## Acceptance Criteria

1. **Section parser produces correct tree from nested headings.** Given a fixture markdown file with headings at mixed levels (e.g., `# Top\n\ntop body\n## Child A\n\nchild body\n### Grandchild\n\ngc body\n## Child B\n\nchild2 body\n# Another Root`), the parser returns a root node "Top" at level 1 from line 1 through the line before "Another Root", with two level-2 children ("Child A" and "Child B"), and "Child A" has one level-3 child ("Grandchild"). Each node's `startLine`/`endLine` spans are correct, inclusive of all body text. Headings appearing inside fenced code blocks (```` ``` ````) are *not* treated as section boundaries.

2. **Rendered DOM structure is correct.** `<MarkdownViewer content={fixtureMd} />` renders each section as a `<section>` element bearing `data-heading="..."` and `data-lines="X-Y"` attributes. Each `<section>` contains a heading element (`<h1>`–`<h6>` matching the section level) followed by the section body rendered to HTML (by markdown-it). Adjacent sections are separated by visual dividers in the DOM. On a content update where only one section changed, only that section's DOM subtree is regenerated — other sections remain untouched.

3. **Section selection with parent/sub-section scoping.** Clicking a section heading (or the whitespace beside it) applies a visible highlight to that section in the DOM (via `data-selected` attribute or an equivalent CSS class). Clicking a *parent* section heading highlights the parent — all descendant sub-sections are visibly included in the selection scope. Clicking a specific *sub-section* heading highlights *only* that sub-section (its parent and siblings remain unselected). Clicking anywhere outside a heading, or pressing Escape, deselects and removes all highlighting.

4. **Code blocks: syntax highlighting and mermaid.** Fenced code blocks tagged with a common language (e.g., `` ```javascript ``) render with syntax-highlighted HTML produced by highlight.js. `` ```mermaid `` blocks render to an inline `<svg>` element produced by the mermaid library on the client. Both appear within the correct section's body in the DOM.

5. **Line number callback fires on selection change.** The `onSectionSelect` callback (if provided) is invoked with the `SectionNode` of the selected section (including its line range) when a section is selected, and with `null` when selection is cleared. This is the integration point consumed by Phase 2 / 02 (cooperative editing UI) to build instruction payloads.

## Unit Tests

- **Section parser — heading hierarchy and line anchoring.** Input: `# Root\n\nroot body\n## Child\n\nchild body\n### Grandchild\n\ngc body\n# Root2\n\nr2 body`. Assert two root nodes. Root ("Root") starts at line 1, ends at line 5. Child starts at line 3, ends at line 5. Grandchild starts at line 5, ends at line 5. Root2 starts at line 6, ends at line 6. Guards parent/child nesting, sibling ordering, and correct line range boundaries.

- **Section parser — code block immunity.** Input containing: `### Real Heading\n\ntext\n\`\`\`\n### Not a heading\nsome code\n\`\`\`\n\n#### Another real heading`. Assert the tree contains exactly two nodes ("Real Heading" at level 3, "Another real heading" at level 4). "Not a heading" does NOT appear as a section node. Guards that `#` patterns inside fenced code blocks are ignored.

- **Section selection — parent vs sub-section scoping.** Render a tree with root "Parent" at h1 containing child "Child" at h2. Click "Parent": both sections show selection styling. Click "Child": only "Child" shows selection styling, "Parent" is not highlighted. Press Escape: no sections highlighted. Guards the scoping rules from the UI/UX design spec.

- **Mermaid SVG inlining.** Render `<MarkdownViewer>` with content containing a fenced `` ```mermaid `` block producing a valid diagram (`graph TD; A-->B;`). Assert the section's rendered body contains an `<svg>` element. Guards the mermaid client-side pipeline from detection through SVG inlining.

## Key Interfaces / Data Structures

### SectionNode (section tree)

The section parser produces an array of root nodes. Each node in the tree:

```
SectionNode = {
  heading: string,        // heading text without '#' prefix (e.g. "Introduction")
  level: number,          // 1–6, matching markdown heading level
  startLine: number,      // 1-indexed source line where this heading appears
  endLine: number,        // 1-indexed source line of the last line belonging to this section
  children: SectionNode[], // nested sub-sections (headings of strictly higher level)
}
```

The root-level tree is an array of `SectionNode` (the top-level headings). This shape is consumed by the section renderer and exposed via `onSectionSelect` for Phase 2.

### MarkdownViewer component

```tsx
<MarkdownViewer
  content={string}
  onSectionSelect={(section: SectionNode | null) => void}
/>
```

- `content` — raw markdown text. Task 04 supplies this from ashd-fetched content (single file or concatenation of container files).
- `onSectionSelect` — optional callback. Fires whenever section selection changes. Phase 2 / 02 wires this to build `{ filePath, lineRange: { start, end }, instruction }` payloads. Task 04 passes an empty handler stub (or omits the prop) until Phase 2.

The component is a pure function (props in, JSX out) per Decision 4 — no React hooks, no local state beyond what is needed for selection highlighting. Selection state lives in DOM attributes (`data-selected`); the callback is the only upward communication.

## Not in Scope

- **Floating instruction box** (text input overlay with "Send" button attached to selected section) — Phase 2 / 02 (studio cooperative editing UI).
- **"Working..." state** (grey overlay with spinner on the selected section after instruction dispatch) — Phase 2 / 02.
- **Coding agent dispatch** (`{ filePath, lineRange, instruction }` delivery to the agent) — Phase 2 / 02. This task only exposes the line range via the `onSectionSelect` callback; the dispatch logic is external.
- **Content loading from ashd** (calling `GET /projects/{id}/file?path=...`) — Task 04 (studio tree ↔ viewer integration). This task receives content as a string prop.
- **Container concatenation** (fetching all numbered files from a container, joining them into one markdown string) — Task 04.
- **Main content routing** (deciding when to render `<MarkdownViewer>` vs placeholder for branch/actors/quality nodes) — Task 04.
- **WebSocket live refresh** (re-rendering affected sections when WS file-change patches arrive) — Phase 2 / 03 (studio WS integration + live refresh).
- **Content caching** (session store, invalidation on WS patches) — Task 04.
- **Error banner for ashd unavailability** — Task 04, per Decision 1c's degrade-on-disconnect behavior.
- **Graceful degradation on markdown parse errors** (catching render failures and displaying raw text with warning banner) — Task 04, which owns the content rendering error boundary per Decision 1c. The `<MarkdownViewer>` itself expects valid markdown input and renders it; the caller (Task 04) wraps it in error handling.

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- None.

**Specific context:**
- Exports `<MarkdownViewer content={rawText} />` component consumed by 04.
- Section selection and line-number anchoring are required by Phase 2 (cooperative editing).
- No ashd dependency — develops against fixture markdown files.
- Mermaid is rendered client-side using the mermaid library.
