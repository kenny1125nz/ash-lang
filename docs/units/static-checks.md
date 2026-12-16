---
{"id": "static-checks", "title": "Static Checks"}
---

## Static Checks

Run `ash check <file>` to validate a script before execution. Add `--json` for machine-readable diagnostics:

```bash
ash check script.ash
ash check script.ash --json
```

Each diagnostic includes a code, message, line and column. Ash checks:

- **Syntax** and statement layout.
- **Names**: bindings, units, agents, types and set members resolve; no use before binding; no rebinding in a scope.
- **Types**: arguments, results, field access, comparisons, interpolation and `return`; optional fields used as `T` only after a not-empty test.
- **Field validation**: regex rules are only on `text`, `file` or `dir` fields and must compile.
- **Exhaustiveness**: every `when` covers its closed set or has an `else`.
- **Determinism**: `eval` blocks contain only built-in logic; no `do`, `run` or unit calls.
- **Returns**: non-`nothing` flows return on every successful path.
- **Loops**: `next` cannot skip a collecting loop result slot; `done`/`next` target an enclosing loop.
- **Handlers**: a failed binding is not in scope in its handler; `recover with` matches the protected call's result type.
- **Fallbacks**: compatible parameters and result type; no fallback cycles.
- **Agents and declarations**: agents have `cli`; every `with` resolves; tasks have `instruct`; code units have `run`; no duplicate declarations or module clashes.

### Diagnostic codes

| Code | Meaning |
| --- | --- |
| `E_PARSE` | Syntax error |
| `E_UNKNOWN_TYPE` | Named type does not resolve |
| `E_UNKNOWN_NAME` | Unit, flow or name does not resolve |
| `E_UNKNOWN_FIELD` | Field not present on the record type |
| `E_UNKNOWN_AGENT` | `with <agent>` does not resolve to an agent |
| `E_DUPLICATE_BINDING` | Name bound twice in one scope |
| `E_DUPLICATE_DECLARATION` | Duplicate top-level type, unit or agent declaration (including imported clashes) |
| `E_REGEX_FIELD_TYPE` | `# /regex/` used on a field that is not `text`, `file` or `dir` |
| `E_REGEX_INVALID` | Field validation regex does not compile |
| `E_WHEN_NOT_EXHAUSTIVE` | `when` misses a closed-set member and has no `else` |
| `E_MISSING_RETURN` | Non-`nothing` flow can finish without returning |
| `E_EVAL_NOT_DETERMINISTIC` | `eval` contains `do`, `run` or a unit call |
| `E_AGENT_MISSING_CLI` | Agent definition has no `cli` clause |
| `E_AGENT_NOT_CALLABLE` | Agent name used as a unit call |
| `E_FALLBACK_CYCLE` | Fallback edges form a cycle |
| `E_FALLBACK_INCOMPATIBLE` | Fallback does not accept inputs or return the original type |
| `E_OPTIONAL_NOT_CHECKED` | Optional field used as `T` without a not-empty test |
| `E_FAILED_BINDING_SCOPE` | Failed binding read inside its own failure handler |
| `E_NEXT_IN_COLLECT` | `next` in a collecting `for each` loop |
| `E_TASK_MISSING_INSTRUCT` | Task declaration has no `instruct` clause |
| `E_LIKE_ERROR` | Sample file for `like @file` could not be read or inferred |
| `E_IO` | File could not be read, including a missing `use` path |
