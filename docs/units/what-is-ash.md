---
{"id": "what-is-ash", "title": "What is Ash?"}
---

## What is Ash?

Ash is a small, typed language for composing units of work under contracts. A unit is one of:

- **code** — deterministic work, normally a shell command
- **task** — agentic work sent to a coding agent CLI
- **flow** — orchestration that sequences, branches, repeats, and handles failures

An `agent` is a static declaration of a CLI target that a task runs on. Ash holds the skeleton of the work; the units do the work.

### Design principles

- **Glue, not a general-purpose language.** Code, task and flow units share one contract shape and are called the same way. Moving a piece of work between code and a task changes one declaration, not its call sites.
- **Typed.** Every value has a type. Scripts are checked before they run, and values crossing unit boundaries are validated at run time against their declared type, field rules and `eval` conditions.
- **Orchestration only.** Ash sequences, chooses, repeats, delegates and handles failure. Arithmetic, string functions, mutable variables, unbounded loops and direct I/O belong in code units.
- **Analyzable.** Units resolve at load time, control flow is static and every loop is bounded. A script can be checked and drawn as a graph before it runs.
- **Natural but lean.** English keywords read as sentences (`for each`, `up to 3 times`, `when`, `on failure`, `otherwise`), and short symbols keep declarations compact (`->`, `:`, `{ }`).

### A first look

```ash
input repo: text

interface Gate {
  ok: bool
  reason?: text
}

agent opencode {
  cli "opencode"
  args ["run"]
}

code preflight(repo: text) -> Gate {
  run "python checks/preflight.py {repo}"
}

task plan(repo: text) -> Gate {
  with opencode
  instruct "Plan the work for {repo}"
}

flow main(repo: text) -> Gate {
  gate = preflight(repo)
  if not gate.ok: fail "preflight: {gate.reason}"
  return plan(repo)
}
```

Run it with `ash main.ash`, validate it with `ash check main.ash`, or inspect its flow graph with `ash graph main.ash`.
