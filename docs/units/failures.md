---
{"id": "failures", "title": "Failures"}
---

## Failures

Every code, task and flow call either delivers its declared result or raises a failure. Failures are implicit: there are no exception declarations and no `error` field to add to result types.

```ash
interface Failure {
  kind: "failed" | "invalid" | "timeout"
  unit: text
  step: text
  reason: text
}
```

| Kind | Raised when |
| --- | --- |
| `failed` | A code unit exits non-zero; a task reports it could not do the work; a `fail` statement runs |
| `invalid` | A result does not match its type, a field validation rule or an `eval` block, including a signal outside its declared set |
| `timeout` | A `within` bound is exceeded |

### At the definition: keep the original promise

A code or task unit attempts its work, uses any declared `retry` attempts, then invokes its named `fallback` once if still unsuccessful. The fallback must accept the original arguments and return the original result type; the checker verifies this.

```ash
code primary() -> text {
  run "exit 1"
  fallback backup
} retry 1

code backup() -> text {
  run "printf backup"
}
```

If the fallback also fails, that failure reaches the caller. Earlier attempts remain visible in events. A conforming result never triggers the fallback.

### At the call site: choose a different route

A call may have one `on failure [name]` clause. It runs only if the callee cannot deliver a result after its own recovery policy.

```ash
review = review-change(repo, plan) on failure f {
  return queue-manual-review(repo, f.reason)
}

x = might-fail() on failure: recover with "safe"
```

- `recover with <value>` rejoins the failed call and substitutes a value that must match the call's result type and `eval` checks.
- `return` exits the enclosing flow with its result; it does not bind the failed call.
- `next` and `done` in a loop handler continue or leave the enclosing loop.
- A new failure inside a handler goes outward, not back into that handler.

### At the flow boundary: handle what escapes

An unresolved failure stops the sequence. A flow's optional trailing `on failure` handler can return a result satisfying the flow's contract. Simply reaching the end of a handler, even after logging, propagates the original failure.

```ash
flow route-review(repo: text, plan: Plan) -> Outcome {
  review = review-change(repo, plan) on failure f {
    return queue-manual-review(repo, f.reason)
  }
  return record-verdict(repo, review)
} on failure f {
  print "{repo}: {f.step} failed: {f.reason}"
}
```

Use `when f.kind` inside a handler to respond differently to the same failure:

```ash
x = fail-it() on failure f {
  when f.kind {
    "failed": print "was failed"
    "invalid": print "was invalid"
    "timeout": print "was timeout"
  }
  recover with "recovered"
}
```

### Failure records are inspect-only

The failure name can be read, logged or used to choose a route, but the failure itself cannot be copied, passed as an argument or returned. At the top level, an unhandled failure ends the run with a non-zero exit code.
