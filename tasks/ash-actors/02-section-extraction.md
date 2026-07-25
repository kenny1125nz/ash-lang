# Phase 2: Section Extraction

## Workspace

Same as Phase 1 — working directory is the repo root. The ash crate source lives at `ash/ash/src/runtime/`. **Do not use absolute paths for any file operation.**

## Context

Step 2 of 5. Phase 1 defined the actor data model.

Leaf node `.md` files use `##` headings to organise content into named sections. An actor's `read` frontmatter declares which sections it needs. This task builds the function that extracts named sections from a leaf node file.

## Task

### 1. Create the sections module

Create `ash/ash/src/runtime/sections.rs` with:

`fn extract_sections(path: &Path, read: &[String]) -> Result<HashMap<String, String>, String>`

Behaviour:
- Read the file. Split on `## ` (level-2 heading delimiter) to find section boundaries.
- A section starts at a `## ` heading line and runs until the next `## ` heading or EOF.
- Content includes the `## ` heading line itself.
- Only sections whose heading text matches an entry in `read` are collected. Matching is exact.
- Return a `HashMap` mapping heading text → content.
- If a heading appears more than once, the last occurrence wins.

Edge cases:
- No `##` headings → return empty map.
- Heading in `read` missing from file → silently omitted from result.
- Empty file, empty `read` → empty map, no error.
- Trailing whitespace on heading line → trim before matching.
- `##` without a space after it (`##Goal`) → not treated as a heading.
- Level-1 (`#`) and level-3+ (`###`) headings → ignored as section boundaries.
- `###` sub-headings within a section → included as part of the parent section's content.

### 2. Register the module

Add `pub mod sections;` to `ash/ash/src/runtime/mod.rs`.

## Unit tests

Tests go in `ash/ash/src/runtime/sections.rs` under `#[cfg(test)] mod tests`. Use inline temp files or string content — whichever is idiomatic for the crate.

| Test | What it verifies |
|---|---|
| `extract_single_section` | File with `## Goal` → extract by name returns content with heading included |
| `extract_multiple_sections` | File with `## Goal`, `## Design` → both returned when both are in `read` |
| `extract_subset` | File with 3 sections, `read` asks for 1 → only that section returned |
| `read_order_preserved` | Not relevant here (order is map-based); covered in Phase 3 |
| `missing_section_skipped` | `read` asks for a section not in the file → silently omitted, no error |
| `empty_read_returns_empty_map` | Empty `read` list → empty `HashMap` |
| `no_headings_in_file` | File with only paragraph text, no `##` → empty map |
| `empty_file` | Returns empty map, no error |
| `heading_whitespace_trimmed` | `## Goal  \n` → heading matched as `"Goal"` |
| `h1_and_h3_ignored` | `# Title` and `### Sub` do not create section boundaries |
| `hash_without_space_ignored` | `##NotAHeading` → not treated as a heading |
| `h3_inside_section_included` | `### Sub` inside a `##` section is part of that section's content |

## Acceptance

- `cargo build -p ash && cargo test -p ash` compiles and passes.

## Do NOT do

- Do not integrate with actors, pipelines, or the tree walker.
- Do not modify `tree.rs`, `main.rs`, or the `actor` module.
- Do not handle prompt assembly (Phase 3).
- Do not use absolute paths.
