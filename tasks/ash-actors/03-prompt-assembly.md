# Phase 3: Prompt Assembly

## Workspace

Same as Phase 1 — working directory is the repo root. The ash crate source lives at `ash/ash/src/runtime/`. **Do not use absolute paths for any file operation.**

## Context

Step 3 of 5. Phase 1 defined the `Actor` type. Phase 2 built section extraction.

This task assembles the final prompt string sent to an agent for a given actor + leaf node combination. The assembly rule is simple: actor body, then the extracted sections appended. If the actor has no `read` list, the full leaf node content (minus frontmatter) is forwarded instead.

## Task

### 1. Create the assembly module

Create `ash/ash/src/runtime/assembly.rs` with:

`fn assemble_prompt(actor: &Actor, leaf_path: &Path) -> Result<String, String>`

Behaviour:
- Start with the actor's `body`.
- If `actor.frontmatter.read` is non-empty:
  - Call `sections::extract_sections(leaf_path, &actor.frontmatter.read)`.
  - Append each section's content in the order they appear in the `read` list (not file order). Sections missing from the file are silently skipped.
  - One blank line separates the actor body from the first appended section.
- If `actor.frontmatter.read` is empty:
  - Read the leaf node file, strip the YAML frontmatter block, append the remainder.
- Missing sections are not errors — no warnings, no placeholders.

### 2. Section stripping helper

A private helper `fn strip_frontmatter(content: &str) -> &str` that returns the body after the closing `---`. If no frontmatter, returns the content unchanged.

### 3. Register the module

Add `pub mod assembly;` to `ash/ash/src/runtime/mod.rs`.

## Unit tests

Tests go in `ash/ash/src/runtime/assembly.rs` under `#[cfg(test)] mod tests`. Tests will need a temporary leaf node file — use `tempfile::tempdir()` or the testing pattern already established in the crate.

| Test | What it verifies |
|---|---|
| `assemble_with_read_sections` | Actor with `read: ["Goal", "Design"]` + leaf with matching sections → prompt = actor.body + `\n## Goal\n...` + `\n## Design\n...` |
| `assemble_section_order_follows_read` | Actor with `read: ["Design", "Goal"]` → sections appear in that order regardless of file order |
| `assemble_missing_section_skipped` | `read: ["Goal", "Nonexistent"]`, file has only Goal → only Goal appended, no error |
| `assemble_empty_read_forwards_full_body` | Actor with empty `read` → prompt = actor.body + full leaf body (frontmatter stripped) |
| `assemble_empty_read_empty_file` | Empty `read` + empty leaf file → prompt = actor.body + `"\n"` |
| `assemble_read_section_includes_heading` | Appended content starts with `## SectionName`, not just the body text |
| `assemble_strips_frontmatter` | Leaf with frontmatter + empty `read` → frontmatter not present in output |

## Acceptance

- `cargo build -p ash && cargo test -p ash` compiles and passes.
- `assemble_prompt` is the only public function in the module.

## Do NOT do

- Do not modify `tree.rs`, `main.rs`, or `eval/`.
- Do not call any agent execution code.
- Do not handle actor discovery or pipeline execution (Phases 4–5).
- Do not use absolute paths.
