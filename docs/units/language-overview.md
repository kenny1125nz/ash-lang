---
{"id": "language-overview", "title": "Language Overview"}
---

## Language Overview

An Ash file is a list of top-level declarations followed by optional statements:

```ash
use "units/shared.ash"          # import declarations from another file
input repos: text[]             # main-flow input
type Outcome = "ok" | "failed"  # named type
interface Plan { ... }          # record type
agent opencode { ... }          # CLI agent definition

code preflight(repo: text) -> bool {
  run "python checks/preflight.py {repo}"
}

task plan(repo: text) -> Plan {
  purpose "draft an implementation plan"
  with opencode
  instruct "Plan {repo}"
}

flow onboard(repo: text) -> Outcome {
  gate = preflight(repo)
  if not gate.ok: fail "preflight failed for {repo}"
  plan(repo)
  return "ok"
}

for each repo in repos {        # top-level statements form the main flow
  onboard(repo)
}
```

### File structure

| Declaration | Purpose |
| --- | --- |
| `use "path.ash"` | Import types, agents and units from another file |
| `input name: T` | Declare a main-flow parameter, with an optional default |
| `type Name = ...` | Type alias, closed set, union, or `like @sample.json` |
| `interface Name { ... }` | Record type with fields and optional validation regexes |
| `agent name { ... }` | CLI agent definition used by tasks |
| `code name(...) -> T { ... }` | Deterministic unit driven by `run` |
| `task name(...) -> T { ... }` | Agentic unit driven by `instruct` |
| `flow name(...) -> T { ... }` | Composition of units and control flow |
| Statements at top level | Shorthand for the file's main flow |

### Lexical notes

- Comments start with `#` and run to the end of the line.
- Names may contain `-` (for example `fix-build`); there is no arithmetic in the language.
- Strings use `"..."` with `{expression}` interpolation. Use `{{` for a literal `{` and `"""..."""` for multi-line text.
- `@path` references a file relative to the declaring file (prompts, samples, retry instructions).
- Every construct with a body takes either `: statement` or `{ ... }`.
- Statements are newline-separated.

### What Ash does not include

Ash has no arithmetic, string or list functions, mutable variables, `while`, recursion, dynamic unit names, or direct file/process/network access outside units. Put that logic in a `code` unit.

### From the previous syntax

Ash v0 replaces the legacy untyped scripting syntax. Notable differences:

- `do` is an inline task expression, not a statement with `with`/`using` clauses only; `exec` is replaced by `run` in `code` units and inline `run`.
- `use` imports a module instead of selecting a default agent.
- `within` is a time bound, not a working-directory block.
- `try { } fail { } upto N` is replaced by `retry`, `fallback`, `on failure` and `recover with`.
- `fn` and `include` are replaced by typed units and `use`.
