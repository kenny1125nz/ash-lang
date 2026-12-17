---
{"id": "file-prompts", "title": "File Prompts and Templates"}
---

## File Prompts and Templates

`@path` in a task's `instruct`, an inline `do`, an inline `ask`, or a `retry ... with @file` clause refers to a file relative to the declaring file:

```ash
task plan-onboarding(repo: text, facts: file) -> Plan {
  with opencode
  instruct @prompts/plan.md
} retry 2 with @prompts/retry.md
```

```ash
do @prompts/review.md
answer = ask @prompts/review.md with fast -> Review
```

### Task instruction files

`instruct @file` reads the file as the task's instruction and renders it as a template over the unit's inputs, just like `instruct "<text>"`.

### Retry feedback files

`retry n with @file` adds extra retry instructions after a failed attempt. The file is a template over the unit's inputs and `{feedback}`, which is the combined `eval` and failure feedback from the previous attempt:

```ash
# prompts/retry.md
The previous attempt was rejected. Fix these issues:
{feedback}
```

If the file has no `{feedback}` placeholder, its rendered contents are appended before the feedback text. `with @file` is only valid on task retries, not code retries.

### Sample types

`@path` is also used for `type Name = like @samples/sample.json`:

```ash
type Finding = like @samples/finding.json
```

### Templates

Text templates interpolate values with `{expression}` and escape a literal opening brace with `{{`:

```ash
task explain(module: text) -> text {
  instruct "Explain module {module} and return a concise summary."
}
```

File prompts (`instruct @file`, `do @file`, `ask @file`, and `retry ... with @file`) use the same template rules. Inline steps render file prompts against the current flow scope; task instructions render against the unit's inputs. A missing file or invalid interpolation fails at run time.

In `run` commands, each interpolation is shell-quoted as one argument, so paths, records and lists are safe to pass through.
