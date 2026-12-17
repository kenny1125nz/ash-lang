# Ash — Feature Reference

Complete reference for the Ash v0 language, contracts, runtime and tooling.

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

## Types

Every value has a type. A script is type-checked before it runs, and values that cross a unit boundary are validated at run time against the declared type and field rules.

### Built-in types

| Type | Values |
| --- | --- |
| `text` | UTF-8 text |
| `number` | Numeric value |
| `bool` | `true` or `false` |
| `file` | Path to an existing file, checked at the boundary |
| `dir` | Path to an existing directory, checked at the boundary |
| `nothing` | No value; the result of a unit that returns nothing (may be omitted) |
| `T[]` | Ordered list of `T` |
| `{ name: T; other?: T }` | Object type literal |
| `"a" \| "b" \| "c"` | Union of string literals (a closed set) |
| `Name` | A named type declared with `type` or `interface` |

### Named types and records

```ash
type Tier = "architectural" | "component" | "leaf"

interface Plan {
  module: text          # /^[a-z][a-z0-9-]*$/
  tier: Tier
  config: file          # /\.json$/
  notes?: text
}
```

- Interfaces declare record types. Fields are required unless marked `?`.
- `type` declares an alias, a closed set (union of quoted string literals), or a union of named types.
- An optional field reads as `nothing` when absent. It can be interpolated or tested with `is empty` / `is not empty`. Using it where a `T` is required is a static error unless it has been narrowed in a branch.
- Records are structural. Fields not declared in the type are not visible to the flow.

### Field validation rules

A trailing `# /regex/` comment on a field declaration is a validation rule:

```ash
interface Artifact {
  name: text    # /^[a-z0-9-]+$/
  path: file    # /\.json$/
  out: dir      # /^build\//
}
```

- Allowed only on fields of type `text`, `file` or `dir`; using one on another type is a static error.
- Each regex is compiled at load time; invalid patterns are static errors.
- The regex matches as written. Anchor with `^` and `$` to require a whole-value match.
- A present field that does not match is an `invalid` contract violation naming the field path. Absent optional fields skip their rule.

### Producing types from samples

```ash
type Finding = like @samples/finding.json
```

`like @sample.json` infers a type from a JSON example: objects become records with all fields required, arrays become `T[]`, strings become `text`, numbers become `number`, booleans become `bool`. `null`, empty arrays and mixed arrays cannot be inferred and must be written explicitly. Inferred types carry no validation rules until you write them out.

### Closed sets

A union of quoted string literals is a closed set:

```ash
type Verdict = "approve" | "revise" | "reject"

flow main(v: Verdict) {
  when v {
    "approve": print "approved"
    "revise": print "rework"
    "reject": print "rejected"
  }
}
```

A value of a closed-set type is valid only if it is one of its members. `when` must cover every member, or have an `else`; the checker enforces this.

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

## Expressions and Text

### Literals

```ash
"text"
"""multi-line
text"""
42
true
false
[a, b]
{ field: value }
```

### Interpolation and escaping

Strings interpolate expressions with `{...}`:

```ash
print "hello {name}"
print "plan: {plan.module} ({plan.tier})"
```

- `{{` produces a literal `{`.
- In `run` commands each `{...}` interpolation is passed as one shell-quoted argument.
- Records and lists render as JSON; `file` and `dir` render as paths; closed-set members render as their word; `nothing` renders as empty text.
- `@path` refers to a file relative to the declaring file and is used for instructions, retry feedback and samples.

### Names, fields and calls

- Access values with `name` and `name.field`.
- Call units with positional or named arguments: `unit(a, b)` or `unit(repo: r, plan: p)`.
- Names may contain `-`, for example `fix-build` and `collect-facts`.

### Inline steps

```ash
style = do "Does {repo} still use class components?" with echo -> bool
sha = run "git rev-parse HEAD" -> text
answer = ask "Summarize {repo}" with fast model "gpt-5-mini" think "low" -> text
```

`do` is an inline task, `run` is an inline code step, and `ask` is a stateless direct LLM request. `do` and `run` accept `-> T`; without it the result is `nothing`. `ask` defaults to `text` and requires `with <llm>`, where the declaration looks up connection settings from `<PREFIX>_*` environment variables or `.env`.

### Conditions

Conditions appear in `if`, `when` and `eval`:

- A `bool` value: `if gate.ok: ...`
- Comparisons: `a is b`, `a is not b`, `a < b`, `a <= b`, `a > b`, `a >= b` (numbers), `x in list`
- Emptiness: `x is empty`, `x is not empty` (text, lists, `nothing`, including optional fields)
- Boolean combination: `not`, `and`, `or`, parentheses

Using `is not empty` narrows an optional field in the guarded branch so it can be used where the non-optional type is required:

```ash
if gate.reason is not empty: print "reason: {gate.reason}"
```

### No computation

The language has no arithmetic operators, string/list functions, or mutable variables. Put computation in a `code` unit and return a typed value.

```ash
code concat(a: text, b: text) -> text {
  run "printf '%s' {a}{b}"
}
```

## Inputs and Modules

### Inputs

`input` declares a parameter of the main flow, with an optional default:

```ash
input repos: text[]
input app: text = "bispricingapp"
```

Values come from the command line as JSON or from a JSON file and are validated against their declared types before the run starts:

```bash
ash run script.ash --input '{"repos": ["api", "web"]}'
ash run script.ash --input @inputs.json
```

When an input is omitted, its default is used. Unknown or missing values are reported as an `invalid` failure before execution begins.

### Modules

`use` imports the declarations of another file (types, agents, units and flows):

```ash
use "units/bitbucket.ash"
use "npm-install.ash"

flow main() {
  npm-install("my-app")
}
```

- Paths are relative to the declaring file.
- The imported file's main flow is callable as a flow named after the file stem (`npm-install.ash` becomes `npm-install`), with its `input` declarations as parameters.
- Name clashes between imported and local declarations are static errors.
- Duplicate declarations in the same file are also errors.

Example `greet.ash`:

```ash
flow main(who: text) {
  print "hello {who}"
}
```

Another file can import and call it:

```ash
use "greet.ash"

flow main() {
  greet("Ash")
}
```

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

## Static Checks

Run `ash check <file>` to validate a script before execution. Add `--json` for machine-readable diagnostics:

```bash
ash check script.ash
ash check script.ash --json
```

Each diagnostic includes a code, message, line and column. Ash checks:

- **Syntax** and statement layout.
- **Names**: bindings, units, agents, types and set members resolve; no use before binding; no rebinding in a scope.
- **Types**: arguments, results, field access, comparisons, interpolation and `return`; optional fields used as `T` only after a not-empty test.
- **Field validation**: regex rules are only on `text`, `file` or `dir` fields and must compile.
- **Exhaustiveness**: every `when` covers its closed set or has an `else`.
- **Determinism**: `eval` blocks contain only built-in logic; no `do`, `run` or unit calls.
- **Returns**: non-`nothing` flows return on every successful path.
- **Loops**: `next` cannot skip a collecting loop result slot; `done`/`next` target an enclosing loop.
- **Handlers**: a failed binding is not in scope in its handler; `recover with` matches the protected call's result type.
- **Fallbacks**: compatible parameters and result type; no fallback cycles.
- **Agents and declarations**: agents have `cli`; every `with` resolves; tasks have `instruct`; code units have `run`; no duplicate declarations or module clashes.

### Diagnostic codes

| Code | Meaning |
| --- | --- |
| `E_PARSE` | Syntax error |
| `E_UNKNOWN_TYPE` | Named type does not resolve |
| `E_UNKNOWN_NAME` | Unit, flow or name does not resolve |
| `E_UNKNOWN_FIELD` | Field not present on the record type |
| `E_UNKNOWN_AGENT` | `with <agent>` does not resolve to an agent |
| `E_DUPLICATE_BINDING` | Name bound twice in one scope |
| `E_DUPLICATE_DECLARATION` | Duplicate top-level type, unit or agent declaration (including imported clashes) |
| `E_REGEX_FIELD_TYPE` | `# /regex/` used on a field that is not `text`, `file` or `dir` |
| `E_REGEX_INVALID` | Field validation regex does not compile |
| `E_WHEN_NOT_EXHAUSTIVE` | `when` misses a closed-set member and has no `else` |
| `E_MISSING_RETURN` | Non-`nothing` flow can finish without returning |
| `E_EVAL_NOT_DETERMINISTIC` | `eval` contains `do`, `run` or a unit call |
| `E_AGENT_MISSING_CLI` | Agent definition has no `cli` clause |
| `E_AGENT_NOT_CALLABLE` | Agent name used as a unit call |
| `E_FALLBACK_CYCLE` | Fallback edges form a cycle |
| `E_FALLBACK_INCOMPATIBLE` | Fallback does not accept inputs or return the original type |
| `E_OPTIONAL_NOT_CHECKED` | Optional field used as `T` without a not-empty test |
| `E_FAILED_BINDING_SCOPE` | Failed binding read inside its own failure handler |
| `E_NEXT_IN_COLLECT` | `next` in a collecting `for each` loop |
| `E_TASK_MISSING_INSTRUCT` | Task declaration has no `instruct` clause |
| `E_LIKE_ERROR` | Sample file for `like @file` could not be read or inferred |
| `E_IO` | File could not be read, including a missing `use` path |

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

## Building from Source

Build the `ash-next` crate:

```bash
git clone https://github.com/kenny1125nz/ash-lang.git
cd ash-lang/ash-next
cargo build --release
```

Run the test suite, including the golden conformance fixtures:

```bash
cargo test
```

Requirements: Rust stable (edition 2021).

## License

AGPLv3

## VS Code Extension

Language support for Ash v0 `.ash` scripts: syntax highlighting, checking, and running.

The extension provides language tooling only — the Ash runtime is a separate CLI. Install it via npm or download it from GitHub Releases:

```sh
npm i -g @ash-lang/cli
```

### Features

- Syntax highlighting for Ash v0 — types and interfaces, regex field rules, agent declarations, tasks, flows, contracts, bounded loops, handlers, interpolation, file references and durations
- Check script — runs `ash check <file> --json` and reports diagnostics inline
- Run script — runs `ash run <file>` and streams stdout/stderr to the output panel
- Stop script — terminates the running script

### Commands

| Command | Title | Description |
|---------|-------|-------------|
| `ash.runScript` | Ash: Run Script | Run the active `.ash` file |
| `ash.checkScript` | Ash: Check Script | Statically check the active `.ash` file |
| `ash.stopScript` | Ash: Stop Script | Stop a running script |

Run from the Command Palette (`Ctrl+Shift+P`) or right-click an `.ash` file in the editor.