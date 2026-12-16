---
{"id": "runtime", "title": "CLI, Events and Runtime"}
---

## CLI, Events and Runtime

### Commands

```bash
ash script.ash                       # run (default command)
ash run script.ash                   # run explicitly
ash check script.ash                 # static checks
ash parse script.ash                 # parse and report the first syntax error
ash graph script.ash                 # flow graph as JSON
ash graph script.ash dot             # flow graph as Graphviz DOT
```

### Running with inputs

```bash
ash run script.ash --input '{"repo": "api"}' --input @more.json
```

`--input` accepts inline JSON (an object), an `@file` path, or a file path containing JSON. Inputs are validated against their declared types before execution.

### Run options

| Flag | Description |
| --- | --- |
| `--input <json\|@file\|file>` | Provide main-flow inputs |
| `--events <path>` | Write the run's event stream as JSONL |
| `--state <path>` | Save a checkpoint after each completed step |
| `--resume <path>` | Resume from a saved state file |
| `--force` | Allow resume even if the source or contracts changed |
| `--interrupt-after <n>` | Simulate interruption after `n` steps |
| `--abort-after <n>` | Abort the run after `n` steps |

Resume loads saved bindings and continues from the first incomplete step. Execution is at least once: a step interrupted before its completion was saved may run again, so effects may happen twice. By default a saved state is pinned to the source hash; resuming after the source changes is refused unless `--force` is passed.

Exit codes: `0` on success, `1` on check/run failure, `2` on usage errors, `3` when interrupted, `130` when aborted.

### Events

Each run emits ordered JSON objects (`run_start`, `step_start`, `step_end`, `call_start`, `call_end`, `print`, `retry`, `fallback`, `handler`, `failure`, `run_end`, and so on). Use `--events` to capture them to a file for auditing or tooling. Telemetry flags include `--telemetry-file`, `--telemetry-filter`, `--telemetry-payload`, `--telemetry-max-size-mb`, `--telemetry-max-files` and `--master` for forwarding to an `ashd` WebSocket endpoint.

### Graph

`ash graph` builds a static graph from the checked source: unit nodes marked `code`, `task` or `flow`, statement nodes, sequence edges, labelled branches, bounded loops, call edges and failure handlers. The same source positions identify steps in events.

### Testing with the echo agent

The built-in `echo` agent returns the rendered prompt unchanged. Tasks with no `with` clause use it, so flows and contracts can be tested without invoking an external CLI.
