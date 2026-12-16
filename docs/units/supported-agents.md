---
{"id": "supported-agents", "title": "Supported Agents"}
---

## Supported Agents

Agents are declared directly in an Ash file with a `cli` command, optional fixed `args`, and optional default `model` and `think` settings. The built-in `echo` agent is always available.

### Common agent declarations

```ash
agent opencode {
  cli "opencode"
  args ["run"]
  model "gpt-5"
  think "high"
}

agent claude {
  cli "claude"
  args ["--print"]
  model "claude-sonnet-4"
}

agent codex {
  cli "codex"
  args ["run"]
}

agent aider {
  cli "aider"
  model "sonnet"
}
```

| Agent | CLI | Typical args | Install |
| --- | --- | --- | --- |
| opencode | `opencode` | `["run"]` | `npm i -g @anomalyco/opencode` |
| claude-code | `claude` | `["--print"]` | `npm i -g @anthropic-ai/claude-code` |
| aider | `aider` | `[]` | `pip install aider-chat` |
| codex | `codex` | `["run"]` | `npm i -g @openai/codex` |
| gemini-cli | `gemini` | `["-p"]` | `npm i -g @google/gemini-cli` |
| kimi | `kimi` | `["-p"]` | see Kimi install docs |
| pi | `pi` | `[]` | `npm i -g @picoglobal/pi` |
| goose | `goose` | `["run"]` | `brew install goose` |
| qwen-code | `qwen` | `["run"]` | `pip install qwen-code` |
| amazon-q | `q` | `["-p"]` | `npm i -g @aws/q` |
| echo | built-in | — | Always available |

### Using an agent

```ash
task review(repo: text) -> text {
  purpose "review the repository"
  with opencode
  instruct "Review {repo} and report the most important issues."
  within 10m
} retry 2
```

A task can override the agent's defaults:

```ash
task quick-review(repo: text) -> text {
  with claude
  model "claude-haiku-4"
  think "low"
  instruct "Review {repo} briefly."
}
```

### Custom agents

Any CLI can be wrapped by an `agent` declaration. The runtime invokes the CLI with its fixed `args` followed by the rendered instruction as the final argument:

```ash
agent my-tool {
  cli "my-tool"
  args ["--prompt", "--yes"]
}
```

`cli` is required; agent definitions are resolved at load time and cannot be called as units. To test flows without an external CLI, omit `with` and use the built-in `echo` agent.
