# @ash-lang/cli

Ash is a small typed language for composing code, tasks and flows under contracts. Declare typed units, give them contracts, and let the runtime check, run and draw the flow.

## Installation

### npm

```bash
npm install -g @ash-lang/cli
```

On `npm install`, the correct platform binary is downloaded from GitHub Releases automatically.

### Prebuilt binaries

Download from [GitHub Releases](https://github.com/kenny1125nz/ash-lang/releases).

Place the binary alongside `ash.js` in the npm package directory if the automatic download fails.

### Requirements

- Rust stable (for building from source)
- Node.js (for npm install)

### Verify the install

```bash
ash check example.ash
```

## Quick Start

Create a file named `hello.ash`:

```ash
input name: text = "world"

flow main() {
  print "hello {name}"
}
```

Run it:

```bash
ash hello.ash
```

Pass inputs from JSON:

```bash
ash run hello.ash --input '{"name": "Ash"}'
# or from a file
ash run hello.ash --input @inputs.json
```

Validate without running, and inspect the graph:

```bash
ash check hello.ash
ash graph hello.ash
ash graph hello.ash dot
```

### Call an agent

Declare an agent CLI and a task, then call it from a flow:

```ash
agent opencode {
  cli "opencode"
  args ["run"]
}

task review(repo: text) -> text {
  purpose "review the repository"
  with opencode
  instruct "Review {repo} and report findings"
  within 10m
} retry 2

flow main(repo: text) {
  print "{review(repo)}"
}
```

When `with` is omitted, the built-in `echo` agent is used — useful for tests and dry runs.

## Language Overview

An Ash file is a list of top-level declarations followed by optional statements:

```ash
use "units/shared.ash"          # import declarations from another file
input repos: text[]             # main-flow input
type Outcome = "ok" | "failed"  # named type
interface Plan { ... }          # record type
agent opencode { ... }          # CLI agent definition

code preflight(repo: text) -> bool {
  run "python checks/preflight.py {repo}"
}

task plan(repo: text) -> Plan {
  purpose "draft an implementation plan"
  with opencode
  instruct "Plan {repo}"
}

flow onboard(repo: text) -> Outcome {
  gate = preflight(repo)
  if not gate.ok: fail "preflight failed for {repo}"
  plan(repo)
  return "ok"
}

for each repo in repos {        # top-level statements form the main flow
  onboard(repo)
}
```

### File structure

| Declaration | Purpose |
| --- | --- |
| `use "path.ash"` | Import types, agents and units from another file |
| `input name: T` | Declare a main-flow parameter, with an optional default |
| `type Name = ...` | Type alias, closed set, union, or `like @sample.json` |
| `interface Name { ... }` | Record type with fields and optional validation regexes |
| `agent name { ... }` | CLI agent definition used by tasks |
| `code name(...) -> T { ... }` | Deterministic unit driven by `run` |
| `task name(...) -> T { ... }` | Agentic unit driven by `instruct` |
| `flow name(...) -> T { ... }` | Composition of units and control flow |
| Statements at top level | Shorthand for the file's main flow |

### Lexical notes

- Comments start with `#` and run to the end of the line.
- Names may contain `-` (for example `fix-build`); there is no arithmetic in the language.
- Strings use `"..."` with `{expression}` interpolation. Use `{{` for a literal `{` and `"""..."""` for multi-line text.
- `@path` references a file relative to the declaring file (prompts, samples, retry instructions).
- Every construct with a body takes either `: statement` or `{ ... }`.
- Statements are newline-separated.

### What Ash does not include

Ash has no arithmetic, string or list functions, mutable variables, `while`, recursion, dynamic unit names, or direct file/process/network access outside units. Put that logic in a `code` unit.

### From the previous syntax

Ash v0 replaces the legacy untyped scripting syntax. Notable differences:

- `do` is an inline task expression, not a statement with `with`/`using` clauses only; `exec` is replaced by `run` in `code` units and inline `run`.
- `use` imports a module instead of selecting a default agent.
- `within` is a time bound, not a working-directory block.
- `try { } fail { } upto N` is replaced by `retry`, `fallback`, `on failure` and `recover with`.
- `fn` and `include` are replaced by typed units and `use`.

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