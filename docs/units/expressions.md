---
{"id": "expressions", "title": "Expressions and Text"}
---

## Expressions and Text

### Literals

```ash
"text"
"""multi-line
text"""
42
true
false
[a, b]
{ field: value }
```

### Interpolation and escaping

Strings interpolate expressions with `{...}`:

```ash
print "hello {name}"
print "plan: {plan.module} ({plan.tier})"
```

- `{{` produces a literal `{`.
- In `run` commands each `{...}` interpolation is passed as one shell-quoted argument.
- Records and lists render as JSON; `file` and `dir` render as paths; closed-set members render as their word; `nothing` renders as empty text.
- `@path` refers to a file relative to the declaring file and is used for instructions, retry feedback and samples.

### Names, fields and calls

- Access values with `name` and `name.field`.
- Call units with positional or named arguments: `unit(a, b)` or `unit(repo: r, plan: p)`.
- Names may contain `-`, for example `fix-build` and `collect-facts`.

### Inline steps

```ash
style = do "Does {repo} still use class components?" with echo -> bool
sha = run "git rev-parse HEAD" -> text
answer = ask "Summarize {repo}" with fast model "gpt-5-mini" think "low" -> text
```

`do` is an inline task, `run` is an inline code step, and `ask` is a stateless direct LLM request. `do` and `run` accept `-> T`; without it the result is `nothing`. `ask` defaults to `text` and requires `with <llm>`, where the declaration looks up connection settings from `<PREFIX>_*` environment variables or `.env`.

### Conditions

Conditions appear in `if`, `when` and `eval`:

- A `bool` value: `if gate.ok: ...`
- Comparisons: `a is b`, `a is not b`, `a < b`, `a <= b`, `a > b`, `a >= b` (numbers), `x in list`
- Emptiness: `x is empty`, `x is not empty` (text, lists, `nothing`, including optional fields)
- Boolean combination: `not`, `and`, `or`, parentheses

Using `is not empty` narrows an optional field in the guarded branch so it can be used where the non-optional type is required:

```ash
if gate.reason is not empty: print "reason: {gate.reason}"
```

### No computation

The language has no arithmetic operators, string/list functions, or mutable variables. Put computation in a `code` unit and return a typed value.

```ash
code concat(a: text, b: text) -> text {
  run "printf '%s' {a}{b}"
}
```
