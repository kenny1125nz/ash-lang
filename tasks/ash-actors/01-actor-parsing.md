# Phase 1: Actor File Parsing

## Workspace

Your working directory is the repo root. Key layout:

```
ash/                    ← ash project
  Cargo.toml            ← workspace (members: ash, ash-wasm, ashd)
  ash/
    Cargo.toml          ← the ash crate you will modify
    src/
      main.rs
      runtime/
        mod.rs
        tree.rs         ← current tree walker, frontmatter parsing
        ...
  tasks/
    ash-actors/         ← these task files
ashco/
  ideas/
    actor-over-directory.md   ← full design document
```

All paths are relative to the working directory. Example: `ash/ash/src/runtime/actor.rs`.

**Do not use absolute paths** — doing so will cause access rejections. Every file operation must use a relative path from the working directory.

## Context

Step 1 of 5. See `ashco/ideas/actor-over-directory.md` for the full design.

Actor files are markdown with YAML frontmatter. They live in `actors/` directories and form a pipeline ordered by numeric prefix. This task builds the data model and the parser that reads them from disk.

## Task

### 1. Define the Actor data model

Create `ash/ash/src/runtime/actor.rs`.

Types needed:

- `ActorFrontmatter` — parsed frontmatter with fields `model`, `agent`, `role` (all `Option<String>`) and `read` (`Vec<String>`). The `read` field is comma-separated in YAML, stored as a list after trimming each item.
- `Actor` — holds the file `path`, its `frontmatter`, and the `body` (everything after the closing `---`, the actor's instructions).
- `ActorPipeline` — wraps a `Vec<Actor>`.

### 2. Parse actor frontmatter

`fn parse_actor_file(content: &str) -> Result<(ActorFrontmatter, &str), String>`

- Extract YAML frontmatter between `---` delimiters. If no frontmatter, return defaults with the entire content as body.
- Parse `model:`, `agent:`, `role:` as simple string values.
- Parse `read:` by splitting on `,`, trimming each segment. Example: `read: Goal, Design` → `vec!["Goal", "Design"]`.
- Ignore unrecognised keys.
- Return the parsed frontmatter and the body slice.

### 3. Load actors from a directory

`fn load_actors(dir: &Path) -> Result<Vec<Actor>, String>`

- Read directory entries. Keep only `.md` files with a numeric prefix (reuse or replicate `tree::extract_numeric_prefix` — make it `pub(crate)` if needed).
- Parse each file via `parse_actor_file`, construct an `Actor`.
- Sort by numeric prefix ascending.
- Return empty vec (not error) if directory doesn't exist or is empty.

### 4. Register the module

Add `pub mod actor;` to `ash/ash/src/runtime/mod.rs`.

## Unit tests

Tests go in `ash/ash/src/runtime/actor.rs` under `#[cfg(test)] mod tests`.

| Test | What it verifies |
|---|---|
| `parse_with_all_fields` | Frontmatter with `model`, `agent`, `role`, `read` all present → all fields populated correctly |
| `parse_read_comma_separated` | `read: Goal, Design` → `vec!["Goal", "Design"]` (trimmed, no trailing spaces) |
| `parse_read_single_item` | `read: Goal` → `vec!["Goal"]` |
| `parse_read_empty` | `read:` with no value → empty `Vec` |
| `parse_no_frontmatter` | File without `---` delimiters → entire content is body, all frontmatter fields `None`/empty |
| `parse_unknown_keys_ignored` | Unknown frontmatter key does not cause an error or appear in output |
| `parse_empty_file` | Empty file → empty body, default frontmatter |
| `load_actors_sorted` | Directory with `02-b.md`, `01-a.md` → actors returned in order `01-a`, `02-b` |
| `load_actors_skips_non_md` | `.txt` files and files without numeric prefix are excluded |
| `load_actors_nonexistent_dir` | Returns `Ok(vec![])`, not an error |

## Acceptance

- `cargo build -p ash && cargo test -p ash` compiles and passes.
- Module registered in `runtime/mod.rs`.

## Do NOT do

- Do not integrate with the tree walker or task execution.
- Do not add CLI flags.
- Do not handle section extraction, prompt assembly, or actor discovery.
- Do not use absolute paths for any file read or write operation.
