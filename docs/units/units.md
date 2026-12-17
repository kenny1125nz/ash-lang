---
{"id": "units", "title": "Units and Contracts"}
---

## Units and Contracts

A unit declaration is its contract: name, typed parameters, result type and clauses. There are three unit kinds: `code`, `task` and `flow`.

### Common contract clauses

| Clause | Meaning | Units |
| --- | --- | --- |
| `purpose "<text>"` | What the unit promises, in a person's words. Shown in events and reviews; for tasks it is part of the instruction. | all |
| `eval [ (name) ] { <condition> }` | Additional acceptance checks beyond the type. `result` is bound by default; `eval(x) { ... }` binds it as `x`. Inputs are also in scope. | all |
| `within <duration>` | Time bound per attempt, using `s`, `m` or `h` (for example `30s`, `15m`, `2h`). | all |
| `retry <n> [with @file]` | Retry on failure, violation or timeout up to `n` more times. `with @file` is task-only. | code, task |
| `fallback <name>` | After the last unsuccessful attempt, call one named unit with the same arguments. Its result must satisfy the original contract. | code, task |

`eval` and `retry` are written after the closing brace of a code or task unit. A flow takes `eval` after its closing brace and may take a trailing `on failure` handler; flows cannot declare `retry`.

`eval` accepts only built-in logic (comparisons, `is`, `in`, field access, boolean operators). It may not call a unit, `do` or `run`. A failed condition is an `invalid` contract violation. On a task retry, all failed `eval` conditions are combined into feedback passed to the next attempt.

### Code units

```ash
code build(repo: text) -> Build {
  run "python build/build.py {repo}"
  within 20m
}
```

- `run "<command>"` is required. Each `{...}` interpolation is passed as one shell-quoted argument; records and lists are passed as JSON.
- A non-zero exit is a `failed` failure with the tail of stderr as the reason.
- The result comes from stdout, or from `output file "<path>"`. The format follows the result type:
  - `nothing` ignores stdout;
  - `text` takes stdout as text;
  - `file` and `dir` take stdout as a path (checked for existence);
  - any other type is parsed from stdout as JSON and validated.
- `output file "<path>"` names an artifact path and returns that `file` value. `output stdout` is the default.

### Task units

```ash
agent opencode {
  cli "opencode"
  args ["run"]
  model "gpt-5"
  think "high"
}

task plan-onboarding(repo: text, facts: file) -> Plan {
  purpose "map the repo onto tiers and draft its config"
  with opencode
  model "gpt-5-mini"
  think "medium"
  instruct @prompts/plan.md
  within 15m
} retry 2 with @prompts/retry.md
```

- `instruct "<text>"` or `instruct @file` is required. The file is a template over the unit's inputs.
- `with <agent>` selects an agent declaration; `model` and `think` override the agent's defaults for this task.
- When `with` is omitted, the built-in `echo` agent is used. It echoes the rendered prompt back (or parses JSON when the result is a typed value), which is ideal for tests and dry runs.
- Task calls have an implicit outcome: the agent either delivers a result or declares a failure.
- On retry, the previous failure/`eval` feedback is passed back directly and, when present, the task's `retry ... with @file` instructions are also included.

### Flow units

```ash
flow onboard(repo: text) -> Outcome {
  gate = preflight(repo)
  if not gate.ok: fail "preflight: {gate.reason}"
  return open-pr(repo, "Onboard {repo}")
} on failure f {
  print "{repo}: {f.step} failed: {f.reason}"
}
```

- A flow has the same contract shape as code and task units, so it can be called wherever a unit can.
- A flow whose result type is not `nothing` must return a matching value on every successful path. A failure can always propagate instead.
- Flows may not call themselves directly or indirectly, keeping the flow graph finite.
- Top-level statements in a file form the file's main flow; `input` declarations are its parameters.
- A flow can end with a handler for failures that escape its body.

### Inline steps

For one-off steps that do not need a declaration:

```ash
do @prompts/review.md
do "Update package.json for {app}. Edit files only." with opencode
verdict = do "Does {repo} still use class components?" with echo -> bool
sha = run "git rev-parse HEAD" -> text
summary = ask "Summarize {repo}" with fast model "gpt-5-mini" think "low" -> text
```

- `do` is an inline task unit, `run` is an inline code unit, and `ask` is a stateless one-shot LLM request.
- `do` and `run` accept `-> T`; without it the result is `nothing`. `ask` defaults to `text`.
- `do` also accepts `with <agent>`, `model "<name>"` and `think "<effort>"`. It defaults to the `echo` agent when `with` is omitted.
- `ask` requires `with <llm>` and accepts optional `model` and `think` overrides. Connection preferences come from `<PREFIX>_BASE_URL`, `<PREFIX>_API_KEY`, optional `<PREFIX>_MODEL`/`<PREFIX>_API` environment variables or `.env` files.
- Inline steps have no retry or fallback, but their call sites can use `on failure`.
