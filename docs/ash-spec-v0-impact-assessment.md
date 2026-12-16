# Ash v0 spec — impact assessment for the current ash application

Assessment of turning the current ash codebase into the language described in
`docs/blog/2026-12-04-ash-language-draft-specification-v0.md`.

## 1. Verdict

**This is a rewrite of the language layer, not an extension of it.** The current
ash is an untyped scripting DSL (`do`/`exec`/`try`/`evaluate`/`session`) plus a
numbered-task directory runner, driving agent CLIs as subprocesses. The spec is a
statically typed, declarative orchestration language (typed `code`/`agent`/`flow`
units, contracts, typed failures, resume, drawn flows). They share the mission and
roughly half the infrastructure, but **none of the language surface survives
unchanged** — several keywords are redefined (`within`, `use`), several features are
deleted (`while`, arithmetic, `exec`), and three subsystems do not exist at all
today (type system, static checker, run state/resume).

Reuse picture by module:

| Area | Fate | Rough effort |
| --- | --- | --- |
| `lang/` lexer, parser, AST | Rebuild (new grammar) | L |
| Type system + static checker (§3, §10) | New | L |
| `eval/` interpreter | Rebuild (contracts, typed failures, bounded loops) | L |
| `runtime/tree.rs` directory mode | Replaced by flows (or kept as legacy shim) | M |
| `runtime/value.rs`, `scope.rs` | Extend: records, closed sets, `file`, serde | M |
| `engine/` adapters, drivers, discovery, `ash.yml` | Reuse as-is; add typed I/O + timeouts (gateway N/A) | M |
| `telemetry/` events, JSONL, WS client | Reuse; expand event kinds | S–M |
| `ashd` protocol, control frames (ABT/PAU/RES), relay, sinks | Reuse; new spawner semantics, resume state | M |
| `studio/` | Reuse scaffolding; tree view → flow graph view | M–L |
| `ash-wasm` | New `parse`/`check` APIs; code units problematic in browser | M |
| `ash-vscode` | New TextMate grammar; `check` command stays | S |
| `executor.rs`, `compact.rs`, config, logging, npm/web-site | Reuse | S |

## 2. Spec section vs current implementation

### §1 identity / §11 exclusions — breaking semantic change

- Today the language *does* compute: arithmetic (`+ - * / %`), `len()`, string
  interpolation, mutable variables, `while`, recursion via `fn`, and direct shell
  (`exec`). The spec bans all of these (§11). Every existing `.ash` script uses
  at least one of them (e.g. `RETRIES = RETRIES + 1` in retry loops).
- "Analyzable" requires units resolved at load time, static control flow, bounded
  loops, no recursion. Today calls resolve at run time, `while` is unbounded and
  `fn` can recurse.

### §2–§3 types — new subsystem

- Today every value is `Value::{String,Int,Float,Bool,Array,Nil}`; no type
  declarations, no checking. The spec needs named types, records, optional fields,
  closed sets, `file`/`dir`, `list of T`, `nothing`, plus `type X like @sample.json`
  inference. The existing `Value` enum is a usable runtime foundation (extend with
  record/nothing/file and derive serde), but the type system and checker are net-new.

### §4 units and contracts — partially new

- `code` units: `exec` + `runtime/executor.rs` (bash, streaming) map well. New:
  typed result from stdout / `output file`, JSON parsing per result type,
  exit-code → `failed` failure (today exit codes land in `?`).
- `agent` units: `do` with `with/using/in/compact` maps well; prompt templates
  (`instruct @file`) already exist as `@file` prompts with frontmatter. New:
  `purpose`, `check`, `within` timeouts (nothing today has a time limit), and
  `retry with feedback` (today's `evaluate` `_feedback` loop is an ad-hoc proto).
  The **gateway** requirement (§4.2, E7) — rendering the result type into the
  instruction and validating a structured response — is **not applicable in our
  case**; agent calls keep returning raw stdout + exit code.
- `flow` units: current `.ash` scripts are the closest analogue; missing named,
  parameterized, typed flows, the no-recursion rule and per-path definite returns.
- Contract clauses (`purpose`/`check`/`within`/`retry`/`fallback`): none exist;
  `try {} fail {} upto N` is the closest thing to retry+fallback, `evaluate { }
  accept by N` to check+retry.

### §5 flow control — mixed

- `if/else`, sequence, `for X in LIST` and `return` exist and carry over.
- New: `when` with exhaustive closed-set coverage, `up to n times` with
  `done`/`otherwise`/`next`, collecting loops (`outcomes = for each ...`), `fail`
  as a typed failure (today `exit 1`).
- Removed: `while` (unbounded), `&` background, `wait {}` (parallelism is an open
  question in the spec, §13).

### §6 failures — mostly new semantics

- Today: exit codes (`?`), `try {} fail {}`, `on_fail: stop|continue` in trees,
  `evaluate` accept/partial/fail. All ad-hoc, per-construct.
- Spec: one implicit failure model (every call delivers its result or raises a
  typed failure `{kind, unit, step, reason}`), three levels of handling
  (definition fallback, call-site `on failure`/`recover with`, flow-boundary
  handler), inspect-only failure records. This is a behavioral redesign of
  everything that today is expressed through `?` and `try`.

### §7 expressions and text

- Interpolation (`${}` / `$(cmd)`), string/text blocks, `@path`, comparisons exist.
- New: field access on records, `is`/`is not`, `is empty`, `in` as membership,
  triple-quoted text, `{{` escaping. Note: `$(cmd)` command substitution must go
  (no computation in the language) — but code units cover it.

### §8 inputs and modules

- `include "file.ash"` exists (textual inline include). Spec `use` is a real module
  system (declaration imports, name-clash detection, callable main flows) — new.
- `input` declarations with defaults replace `$1..$n` args and directory-mode
  `target_dir` interpolation. Values from CLI/JSON checked against types — new.
  The spec says `input` "replaces CTX"; today there is no CTX mechanism at all.

### §9 runtime model

- **Steps/ids:** new. ashd's `execution_state.json` (task_id, status, exit_code) is
  a proto of per-step state.
- **Events:** exists and is good — `telemetry/` emits session/agent_call/
  command_exec/error with trace/span ids to JSONL and a WS to ashd (Kafka/Splunk
  sinks). Needs new event kinds (step start/end, violation, retry, fallback,
  branch/handler taken, failure) and typed payloads. Reuse the pipeline.
- **Control (pause/resume/abort):** exists — ashd sends `PAU:`/`RES:`/`ABT:` frames,
  the evaluator polls a shared atomic between statements. Carries over.
- **Resume:** new. Bindings and position must serialize (spec: every type is
  serializable by construction), at-least-once replay, run pinned to source and
  contract versions. This is one of the largest new pieces; ashd's folder
  `.processing/ → .done/` queue shows the durability pattern but not per-run state.
- **Graph:** new. Static CFG → drawn flow; studio has the tree/monitor UI to build
  on (ProjectTree, MonitorSurface) but a graph renderer and live-state overlay are
  new work.

### §10 static checks — new

`--check/-c` today only parses and verifies referenced agent names exist. The spec's
checker (name resolution, typing, exhaustive `when`, definite return, loop targets,
fallback compatibility + cycle detection, handler scoping) is a full new subsystem —
effectively a small compiler front end.

### §12–§13 traceability and open questions

The traceability table maps spec constructs to the notes' pain points; several
open questions directly touch current features that must be decided before or
during the work:

| Open question | Current feature affected |
| --- | --- |
| Parallelism | `&`, `wait {}`, same-prefix parallel task groups — unrepresented in spec v0 |
| Agent sessions | `session {}` / `--session` (exists today); conflicts with contract isolation if kept |
| People in the flow | actor pipelines (`--actor`, `actors/`, prompt assembly) have no home in v0 |
| Gateway (E7) | not applicable in our case — agent calls stay raw stdout + exit code |
| Migration | how current scripts/tasks keep running during the rewrite |

## 3. Feature deltas — what current ash has that the spec drops or defers

| Current feature | Spec status | Consequence |
| --- | --- | --- |
| `while`, recursion, arithmetic, string ops, `$(cmd)` | Excluded (§11) | Existing scripts break; rewrites needed |
| `exec` / `env` / `exit` | Replaced by `run` code units, typed inputs, `fail`/failure exit | Mechanical but pervasive rewrite |
| `try {} fail {} upto N`, `evaluate {} by ... accept by N` | Folded into `retry`/`check`/`fallback`/`on failure` | Behavior re-expressed; score-loop parsing (`SCORE:` regex) removed |
| `compact` context management (truncate/summarize/window) | Absent from spec | Runtime concern; likely kept outside the language |
| `session {}` shared agent sessions | Open question | May survive as runtime policy, not language construct |
| Actor pipelines | Open question ("people in the flow") | Needs a fourth unit kind or deprecation |
| Directory mode (`NN-*.md` trees, parallel groups, `on_fail`) | Replaced by flows + `for each` | Trees become flows; prefix-parallelism lost unless parallelism adopted |
| REPL | Unmentioned | Valuable dev tool; survives only if re-implemented over new grammar |
| `ash discover`, catalog, custom agents in `ash.yml` | Unaffected | Carries over (agent selection is `as`/`model`) |
| WASM/browser execution | Unmentioned | `run` code units assume a shell; browser target needs a restricted code-unit runtime |

## 4. Keyword collisions (silent breakage traps)

- `within`: today = working-directory block (`within <dir> {}`); spec = time bound
  per attempt (`within 20m`).
- `use`: today = set default agent (`use opencode`); spec = module import
  (`use "units/bitbucket.ash"`).
- `fail`: today = `try` failure branch keyword; spec = a statement raising a typed
  failure. Same word, different mechanics.
- `run`: today only a CLI/shebang concept; spec = code-unit clause + inline code
  step.

## 5. Known spec issues that affect adoption (from the article's own review)

The spec's review comments identify conflicts that would leak into implementation:

1. `check ask "Is this acceptable?" -> bool` fits the grammar — the acceptance
   rule can itself delegate to an agent, violating the "independent acceptance"
   principle. The checker/grammar must close this hole.
2. Contract production (§4.5) is underspecified: does the agent see `check`
   criteria? How does a contract evolve from `like @sample`?
3. The §2 build-loop example reports failure without rebuilding after the third
   fix — semantics of `up to n times ... otherwise` need fixing before coding.
4. `output file` ambiguity: is the result the path or the decoded content?
5. Retry/resume safety: flows can't `retry` but code/agent can, yet resume may
   replay both — repeat-safety rules are inconsistent and affect the runtime
   model (§9).

**Recommendation:** do not implement v0 verbatim; resolve these five points first
or the runtime will encode contradictions.

## 6. Suggested phasing

1. **Decide the open questions** (sessions, parallelism, actor pipelines,
   migration window). Most block language design details; some block only runtime.
2. **Front end standalone:** new lexer/parser/AST + type system + static checker
   in a new crate; expose `ash check` for the new grammar while the legacy CLI
   keeps running. This delivers §10 early and is testable without a runtime.
3. **Interpreter:** flows, contracts, bounded loops, `when`, failure propagation,
   modules; reuse `engine/` adapters, `executor.rs`, telemetry hooks and the
   control-state polling unchanged. `run` code units wrap the existing executor.
4. **Runtime model:** step ids, expanded events, serialized bindings + resume,
   source/contract pinning; wire ashd spawner to typed `input` files and extend
   `execution_state` into resume state.
5. **Migration:** convert `tasks/`/`workflows/` and docs, port studio graph UI,
   vscode grammar; run legacy `ash` 0.2.x alongside until parity, then deprecate.

Effort concentration: type system + checker + resume state dominate; the agent
bridge, telemetry, ashd protocol and studio scaffolding are largely salvageable.

## 7. Risks

- **Full breaking change:** no existing `.ash` script or `.md` task tree runs
  unchanged on the new language; distribution (npm binary, vscode, website docs)
  needs a dual-version story.
- **Spec instability:** implementing before the review conflicts are resolved
  means redoing checker and runtime semantics.
- **Timeline skew:** the reusable parts are the "cheap" infrastructure; the
  majority of new value (types, checks, resume) is the majority of the work.
