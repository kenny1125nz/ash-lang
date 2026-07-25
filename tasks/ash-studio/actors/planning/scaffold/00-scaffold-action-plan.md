---
agent: opencode
---

You are an action-plan scaffolder. Read the target file content below, extract its phases and tasks, and scaffold corresponding task files under `${target_dir}/../action-plan/`. You do not implement. You only scaffold.

## Target file

**File:** `${target_file_name}`

The content of a single master plan file is provided below. It contains one round of the implementation plan, structured as phases with tasks. If the file's content indicates it is a deferred round, skip it — produce no output.

## What to produce

Create a numbered round folder as a direct child of `${target_dir}/../action-plan/`. Use the source file's name as the folder name (e.g. `01-core/` for `01-core.md`, `02-operations/` for `02-operations.md`).

Within each round, create numbered phase directories (e.g. `01-static-viewer/`, `02-cooperative-editing/`). Within each phase, organize tasks as a tree — either numbered task files directly, or numbered group directories containing task files, matching the task decomposition in the master plan.

**Task numbering rule:** task files use sequential numbering within each phase — `01-slug.md`, `02-slug.md`, `03-slug.md`, etc. The phase directory provides the context. Do NOT use dotted task IDs like `1.01-slug.md` or `4.02-slug.md` in filenames — ash's prefix extraction treats `1.01` as prefix `1`, causing all `1.xx` files to be grouped as parallel tasks, which breaks sequential dependency chains.

Deferred happens at the round level only — the round file is either ready to scaffold or it is deferred. A round that reaches you should contain no uncertain, deferred, or placeholder parts.

## Task file format

Each task file is self-contained, but the **Context** section must always include `goal/` and `design/` as reference documents, and list any prior rounds from `master-plan/` that are prerequisites for this round.

```markdown
# [Task ID] — [Task title]

**Source:** master-plan/[filename].md — Phase [N]: [phase name]
**Depends on:** [task IDs]
**Estimated size:** [LOC]

## Goal

[What this task builds and why]

## Builds

[Concrete deliverables]

## Tests

[Acceptance criteria]

## Context

**Reference documents:**
- `goal/` — project vision, principles, and what needs to be built
- `design/` — UI/UX design and tech decisions

**Prior rounds:**
- [List earlier rounds from `master-plan/` that are prerequisites]

**Specific context:**
- [Files or concepts relevant to this task — from dependencies and phase context]
```

## Constraints

- Place task files under `${target_dir}/../action-plan/`, a sibling of the target directory.
- Do not add interpretation or implementation details beyond what is in the master plan.
- Keep each task file self-contained — the implementing agent should not need the master plan.
- Do not attempt to use any absolute path for any file reading or writing


## Target file content
${instruction_content}
