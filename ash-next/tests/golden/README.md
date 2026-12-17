# Ash Next — Golden Conformance Set

This directory defines the target behaviour of the new Ash language
(spec: `../docs/blog/2026-12-04-ash-language-draft-specification-v0.md`)
before the compiler/interpreter is implemented.

Each fixture is an `.ash` program paired with a same-stem `.json` expectation.

## Layout

| Directory | Purpose | Expectation `phase` |
| --- | --- | --- |
| `check_ok/` | Valid programs that must pass static checks | `"check"`, `"expect": "ok"` |
| `check_err/` | Invalid programs that must produce diagnostics | `"check"`, `"expect": "error"` |
| `parse_err/` | Syntactically invalid programs | `"parse"`, `"expect": "error"` |
| `run/` | Valid programs with deterministic runtime behaviour | `"run"`, `"expect": "ok" \| "error"` |
| `events/` | Event sequence expectations for runs | `"events"` |
| `graph/` | Static graph node/edge expectations | `"graph"` |
| `resume/` | Interrupt/checkpoint/resume expectations | `"resume"` |
| `modules/` | Supporting imported `.ash` files for `use` cases | — |
| `samples/` | Supporting `@file` samples | — |

## Expectation schema

### Successful check

```json
{
  "phase": "check",
  "expect": "ok"
}
```

### Failed check / parse

```json
{
  "phase": "check",
  "expect": "error",
  "diagnostics": [
    { "code": "E_UNKNOWN_TYPE", "line": 1 }
  ]
}
```

- `line` is 1-based and optional (omitted when the diagnostic location is global,
  e.g. a fallback cycle).
- Diagnostics are matched as an unordered multiset of `(code, line)` pairs.
- Diagnostic codes are stable identifiers; human wording is not golden.

### Runtime case

Success:

```json
{
  "phase": "run",
  "expect": "ok",
  "stdout": ["line 1", "line 2"]
}
```

Failure:

```json
{
  "phase": "run",
  "expect": "error",
  "exit_nonzero": true,
  "stdout": ["..."],
  "stderr_contains": "reason"
}
```

- `stdout` is the exact list of emitted log lines, in order.
- `exit_nonzero: true` means a non-zero exit status is required (exact code is
  not fixed by the spec).
- Optional `"inputs": { ... }` maps main-flow input names to JSON values; when
  omitted, defaults declared with `input name: T = ...` are used.

## Diagnostic code registry

| Code | Meaning |
| --- | --- |
| `E_PARSE` | Syntax error |
| `E_UNKNOWN_TYPE` | Named type does not resolve |
| `E_UNKNOWN_NAME` | Unit/flow/name does not resolve |
| `E_UNKNOWN_FIELD` | Field not present on the record type |
| `E_UNKNOWN_AGENT` | `with <agent>` does not resolve to an agent |
| `E_DUPLICATE_BINDING` | Name bound twice in one scope |
| `E_DUPLICATE_DECLARATION` | Duplicate top-level type/unit declaration |
| `E_REGEX_FIELD_TYPE` | `# /regex/` used on a field that is not `text`, `file` or `dir` |
| `E_REGEX_INVALID` | Field validation regex does not compile |
| `E_WHEN_NOT_EXHAUSTIVE` | `when` misses a closed-set member and has no `else` |
| `E_MISSING_RETURN` | Non-`nothing` flow can finish without returning |
| `E_EVAL_NOT_DETERMINISTIC` | `eval` contains `do`, `run` or a unit call |
| `E_AGENT_MISSING_CLI` | Agent definition has no `cli` clause |
| `E_AGENT_NOT_CALLABLE` | Agent name used as a unit call |
| `E_FALLBACK_CYCLE` | Fallback edges form a cycle |
| `E_FALLBACK_INCOMPATIBLE` | Fallback does not accept inputs / return the original type |
| `E_OPTIONAL_NOT_CHECKED` | Optional field used as `T` without a not-empty test |
| `E_FAILED_BINDING_SCOPE` | Failed binding read inside its own failure handler |
| `E_NEXT_IN_COLLECT` | `next` in a collecting `for each` loop |
| `E_TASK_MISSING_INSTRUCT` | Task declaration has no `instruct` clause |
| `E_UNKNOWN_LLM` | `ask ... with <llm>` does not resolve to an `llm` declaration |
| `E_ASK_MISSING_LLM` | `ask` expression has no `with <llm>` reference |
| `E_LLM_MISSING_PROVIDER` | `llm` declaration has no valid `provider` clause |
| `E_LLM_NOT_CALLABLE` | `llm` name used as a unit call |

## Corpus validation

`cargo test --test golden` validates the corpus, runs every `parse_err`
fixture through the parser, every `check_ok`/`check_err`/`run` fixture through
the checker, and executes all `run` fixtures against the interpreter. All
parse/check/run/event/graph/resume fixtures are currently green (`cargo test`).
