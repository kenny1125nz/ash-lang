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

## LLM blocks and `ask`

For direct one-shot model calls that do not need a CLI coding agent, declare an `llm` block and use an `ask` expression:

```ash
llm fast {
  provider "openai"
  model "gpt-5-mini"    # optional default override
  think "low"           # optional reasoning effort
}

flow main(repo: text) -> bool {
  answer = ask "Does {repo} still use class components?" with fast -> bool
  return answer
}

draft = ask @prompts/review.md with fast model "gpt-5" think "low" -> Review
```

- `provider` is a lookup key for connection preferences, not a hardcoded adapter. Provider `openai` uses the `OPENAI_` prefix; `my-openai` becomes `MY_OPENAI_`.
- Put connection settings in the process environment or a `.env` file in the script directory (then the current directory): `<PREFIX>_BASE_URL` (or `<PREFIX>_URL`), `<PREFIX>_API_KEY`, optional `<PREFIX>_MODEL`, and optional `<PREFIX>_API` (`openai-compatible` by default; `openai` and `anthropic` are also supported).
- Model precedence is `ask model` > `llm` block `model` > `<PREFIX>_MODEL`. `think` precedence is `ask think` > `llm` block `think`; it is never read from the environment.
- `ask` is stateless and does not read or modify repository files. It defaults to `text` when `-> T` is omitted. An unknown or missing `with <llm>` is a static error.
- `llm` names are separate from `agent` and unit names; colliding declarations are rejected. `llm` names cannot be called as units.
