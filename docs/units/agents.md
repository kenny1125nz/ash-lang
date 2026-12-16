---
{"id": "agents", "title": "Agents"}
---

## Agents

An `agent` declaration is a static, reusable definition that wraps one CLI-based coding agent target. Agents are not units: they cannot be called, have no contract clauses and do not appear as nodes in the flow graph.

```ash
agent opencode {
  cli "opencode"
  args ["run"]
  model "gpt-5"
  think "high"
}
```

### Agent clauses

| Clause | Required | Meaning |
| --- | --- | --- |
| `cli "<path or command>"` | yes | The agent CLI executable |
| `args ["arg", ...]` | no | Fixed arguments passed before the prompt |
| `model "<name>"` | no | Default model passed to the CLI adapter |
| `think "<effort>"` | no | Default reasoning effort (free-form string; each CLI defines its own levels) |

- Every named agent is resolved at load time. An unknown `with <agent>` is a static error.
- An agent definition without `cli` is a static error.
- Agents cannot be called as units (`opencode()` is an error).

### Selecting an agent in a task

```ash
task review(repo: text) -> Review {
  purpose "review the onboarding change"
  with opencode
  model "gpt-5-mini"    # optional override
  think "medium"        # optional override
  instruct @prompts/review.md
}
```

`with` selects the agent declaration. `model` and `think` on the task override the selected agent's defaults for that task only.

### Selecting an agent in an inline step

```ash
draft = do "Summarize {repo}" with opencode model "gpt-5-mini" think "low" -> text
```

### Default agent

When `with` is omitted on a task or inline `do`, the built-in `echo` agent is used. It returns the rendered prompt unchanged (or parses JSON when a typed result is requested), which makes tests and dry runs deterministic.

### Seeing the agent list

The [Supported Agents](supported-agents.md) page lists common CLI agent declarations.
