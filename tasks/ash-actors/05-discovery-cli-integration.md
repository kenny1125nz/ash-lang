# Phase 5: Actor Discovery, CLI, and Tree Walker Integration

## Workspace

Same as Phase 1 — working directory is the repo root. The ash crate source lives at `ash/ash/src/runtime/`. **Do not use absolute paths for any file operation.**

## Context

Step 5 of 5. Phases 1–4 provide all the building blocks. This task wires everything into the tree walker and CLI, and implements actor discovery.

The full resolution chain:
1. If the leaf node frontmatter has `actors: false`, the pipeline is bypassed (opt-out).
2. If `--actor <file>` was passed, that single file is the pipeline for all leaves.
3. If `--actors <dir>` was passed, that directory provides the pipeline for all leaves.
4. Otherwise, walk up from the leaf node's directory looking for the nearest `actors/` folder.
5. If nothing is found, fall back to standard one-shot directory mode.

## Task

### 1. Create the discovery module

Create `ash/ash/src/runtime/discovery.rs` with:

`fn resolve_actors(leaf_path: &Path, actors_opt_out: bool, cli_actor_file: Option<&Path>, cli_actors_dir: Option<&Path>, root: &Path) -> Result<Option<ActorPipeline>, String>`

Implements the resolution chain described above. The nearest `actors/` search walks up from `leaf_path.parent()` and stops at `root` (the walk config's root directory, so it doesn't leak outside the target tree).

### 2. Extend data types in tree.rs

**`Frontmatter`** — add `actors: Option<bool>`. Parse `actors: false` from leaf node YAML frontmatter.

**`Task`** — add `actors_opt_out: bool`. Set to `true` when frontmatter has `actors: false`.

**`WalkConfig`** — add `cli_actor_file: Option<PathBuf>` and `cli_actors_dir: Option<PathBuf>`.

### 3. CLI flags in main.rs

Add three flags to the argument parsing loop:

| Flag | Effect |
|---|---|
| `--actor <file>` | Sets `cli_actor_file` |
| `--actors <dir>` | Sets `cli_actors_dir` |
| `--force` | Skips actor conflict confirmation |

`--actor` and `--actors` are mutually exclusive — passing both is an error.

### 4. Conflict detection

Before executing tasks, if both an `actors/` folder exists somewhere in the target tree **and** `--actor`/`--actors` was provided:
- With `--force`: CLI wins, `actors/` folders are ignored.
- Without `--force`: prompt the user. If denied, exit.

### 5. Wire into the tree walker

In `execute_md_task` (or the dispatch point in `run_tree`):
- Call `resolve_actors` for the leaf node.
- If an `ActorPipeline` is returned: call `pipeline::run_actor_pipeline(...)` instead of the existing one-shot execution.
- If `None` is returned: fall through to the existing one-shot `eng.execute()` call (backward compatible).
- If an `Err` is returned: log it and return `false`.

The `.ash` task path (`execute_ash_task`) is not affected — actors only apply to `.md` tasks.

### 6. Register the module

Add `pub mod discovery;` to `ash/ash/src/runtime/mod.rs`.

## Unit tests

Tests go in `ash/ash/src/runtime/discovery.rs` under `#[cfg(test)] mod tests`. Use `tempfile::tempdir()` to create test directory structures.

| Test | What it verifies |
|---|---|
| `opt_out_returns_none` | `actors_opt_out = true` → returns `Ok(None)` regardless of what's on disk |
| `cli_single_actor_file` | `--actor` points to a valid `.md` file → returns pipeline with one actor |
| `cli_single_actor_file_missing` | `--actor` points to nonexistent file → returns `Err` |
| `cli_actors_dir` | `--actors` points to a directory with actor files → returns pipeline with all actors sorted |
| `cli_actors_dir_empty` | `--actors` directory has no valid actor files → returns `Ok(None)` |
| `cli_actor_and_actors_mutually_exclusive` | Covered in integration / CLI test, not unit-testable at module level |
| `nearest_actors_folder` | `tasks/01-foo/actors/01-x.md` → leaf `tasks/01-foo/01-leaf.md` resolves to that `actors/` folder |
| `nearest_actors_walks_up` | Leaf deep in tree, `actors/` at root → root `actors/` is found |
| `nearest_actors_stops_at_root` | `actors/` exists outside `root` → ignored, returns `None` |
| `nearest_actors_overrides_parent` | `tasks/actors/` has 01-a.md, `tasks/01-sub/actors/` has 01-b.md → leaf in `01-sub/` uses the sub-folder |
| `no_actors_anywhere_returns_none` | No actors in tree, no CLI args → `Ok(None)` |
| `cli_overrides_tree_actors` | Both tree `actors/` and `--actors` → CLI actors are returned (resolution logic occurs in `resolve_actors`, conflict prompt happens upstream in `run_tree`) |

## Acceptance

- `cargo build -p ash && cargo test -p ash` compiles and passes.
- `ash tasks/` without actors → standard one-shot mode (backward compatible).
- `ash --actor ./review.md tasks/` → uses single actor for all leaves.
- `ash --actors ./my-actors tasks/` → uses external actor directory for all leaves.
- `--actor` and `--actors` together → error, non-zero exit.
- Leaf with `actors: false` → one-shot for that leaf only.
- Tree `actors/` folder + `--actors` → confirmation prompt (suppressed by `--force`).
- Dry-run shows actor names/models without executing.

## Do NOT do

- Do not modify `execute_ash_task` — actors only apply to `.md` tasks.
- Do not implement conditional actors, result caching, or interactive loops.
- Do not change the `.ash` script evaluation path.
- Do not use absolute paths.
