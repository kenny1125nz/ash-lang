---
{"id": "control-flow", "title": "Control Flow"}
---

## Control Flow

Statements run in order. Every construct with a body takes either `: statement` (one statement) or `{ ... }` (a block).

### Bindings and sequence

```ash
name = "world"
count = 42
gate = preflight(repo)
print "hello {name}"
```

- `name = <expression>` binds a value.
- A name is bound once per scope; a loop body gets a fresh scope on each pass.
- Reassigning a name in the same scope is a static error.

### Choice

```ash
if not gate.ok: fail "preflight: {gate.reason}"

if findings is empty: print "nothing to fix"
else if "critical" in levels: escalate(repo, findings)
else {
  for each finding in findings: fix-finding(repo, finding)
}
```

Conditions are a `bool` value or a comparison: `is`, `is not`, `<`, `<=`, `>`, `>=` (numbers), `is empty`, `is not empty` (text, lists, `nothing`), `in` (list membership), combined with `and`, `or`, `not` and parentheses.

### Branching on a closed set

```ash
when review.verdict {
  "approve": open-pr(repo, "Onboard {repo}")
  "revise":  rework(repo, review.notes)
  "reject":  fail "rejected: {review.notes}"
}
```

- `when` branches on a value; arm labels are quoted strings.
- A `when` on a closed set must cover every member, or end with `else`. This is checked before the run.
- Use `when f.kind` inside a failure handler to branch on `failed`, `invalid` or `timeout`.

### Repetition

```ash
for each finding in findings: fix-finding(repo, finding)

outcomes = for each repo in repos: onboard(repo)

up to 3 times {
  b = build(repo)
  if b.passed: done
  fix-build(repo, b.log)
} otherwise: fail "build still failing after 3 fixes"
```

- `for each x in <list>` runs its body once per element. When the body is a single expression or call, the loop can be bound, and its value is the list of results.
- `up to n times` repeats its body at most `n` times.
- `done` leaves the innermost loop.
- `otherwise` runs only if `up to` ran out without `done`.
- `next` skips the remainder of the current iteration. In `up to`, that iteration counts toward the bound. A collecting `for each` cannot use `next` to skip a result slot; the checker rejects it.

There is no unbounded loop (`while` does not exist).

### Ending a flow

- `return <expression>` ends the flow with its result, which must match the flow's declared result type. A flow that returns `nothing` can use a bare `return` or simply finish its body.
- `fail "<reason>"` ends the flow with a failure of kind `failed`.

### Jumping out of failure handlers

Inside a call-site or loop failure handler, `next` and `done` target the enclosing loop, and `return` exits the enclosing flow:

```ash
for each repo in repos {
  onboard(repo) on failure f {
    print "{repo} skipped ({f.kind}): {f.reason}"
    next
  }
}
```
