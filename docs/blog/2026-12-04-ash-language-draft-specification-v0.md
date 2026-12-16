---
title: "Ash language: draft specification (v0)"
date: 2026-12-04
source: https://blog.kennyliu.work/
---

# Ash language: draft specification (v0)

> Status: **draft for discussion.** Not implemented, and not compatible with the current ash. It follows the conclusions in flow-control-design.md: the philosophy (§2), contracts as the focus (§3.1), typed structured data (§4.1) and the DSL hypothesis (§7.3). Examples are illustrative.

## 1. What the language is

Ash is a small typed language for composing units of work under contracts. A unit is **code** (coded logic), a **task** (agentic logic) or a **flow** (a composition of units); an `agent` is a static CLI target that a task runs on. Ash holds the skeleton of the work; the units do the work.

- **Glue.** Code, task and flow units share one contract shape and are called the same way. The kind is declared once, on the unit, so moving a part between code and a task changes one declaration and no call site (placement is a standing judgement). The kind stays visible in the declaration, in events and in the drawn flow.
- **Typed.** Every value has a type. A flow is type-checked before it runs, and every value that crosses a unit boundary is checked at run time against its declared type.
- **Orchestration only.** The language sequences, chooses, repeats, delegates and handles failure. It does not compute: no arithmetic, no string functions, no mutable variables, no direct I/O. Anything else belongs in a unit.
- **Natural but lean.** English keywords where they read as a sentence (`for each`, `up to 3 times`, `when`, `do`, `fail`, `otherwise`); short familiar symbols where words would only add length (`->`, `:`, `{ }`). No filler words.
- **Analyzable.** Units are resolved at load time, control flow is static and every loop is bounded, so a file can be validated before it runs and drawn as a flow.

## 2. A first look

Shaped after the CodeSentinel onboarding case (notes §5):

```ash
use "units/bitbucket.ash"   # provides open-pr, queue-manual-review, notify-owner (each -> Outcome)

input repos: text[]

interface Gate {
  ok: bool
  reason?: text
}

type Tier = "architectural" | "component" | "leaf"

interface Plan {
  module: text          # /^[a-z][a-z0-9-]*$/
  tier: Tier
  config: file          # /\.json$/
}

interface Build {
  passed: bool
  log: file
}

interface Review {
  verdict: "approve" | "revise" | "reject"
  notes: text
}

type Outcome = "opened" | "queued" | "escalated"

agent opencode {
  cli "opencode"
  args ["run"]
}

agent claude {
  cli "claude"
}

code preflight(repo: text) -> Gate {
  run "python checks/preflight.py {repo}"
}

code collect-facts(repo: text) -> file {
  run "python collect/facts.py {repo}"
  output file "work/{repo}/facts.json"
}

code cached-facts(repo: text) -> file {
  run "python collect/cached_facts.py {repo}"
}

task plan-onboarding(repo: text, facts: file) -> Plan {
  purpose "map the repo onto CodeSentinel tiers and draft its config"
  with opencode
  instruct @prompts/plan.md
  within 15m
} retry 2 with @prompts/retry.md

code apply-plan(repo: text, plan: Plan) {
  run "python apply/apply_plan.py {repo} {plan}"
}

code build(repo: text) -> Build {
  run "python build/build.py {repo}"
  within 20m
}

task fix-build(repo: text, log: file) {
  with opencode
  instruct "Fix the build errors listed in {log}. Change code only."
  within 30m
}

task backup-review(repo: text, plan: Plan) -> Review {
  with opencode
  instruct @prompts/review.md
}

task review-change(repo: text, plan: Plan) -> Review {
  purpose "judge whether the onboarding change is ready for a PR"
  with claude
  instruct @prompts/review.md
  fallback backup-review        # same promise, another route: must also deliver a Review
}

flow onboard(repo: text) -> Outcome {
  # Failure needs no declaration: every call either delivers its result or raises a failure.
  # Without a handler, a failure stops this flow and propagates to the caller.
  gate = preflight(repo)
  if not gate.ok: fail "preflight: {gate.reason}"

  # Call-site recovery that rejoins the sequence: this flow prefers stale facts to none.
  facts = collect-facts(repo) on failure: recover with cached-facts(repo)
  plan = plan-onboarding(repo, facts)
  apply-plan(repo, plan)

  up to 3 times {
    b = build(repo)
    if b.passed: done
    fix-build(repo, b.log)
  } otherwise: fail "build still failing after 3 fixes"

  # If review-change cannot deliver a Review even after its fallback, take a different route.
  review = review-change(repo, plan) on failure f {
    # The recovery call can have its own handler.
    return queue-manual-review(repo, f.reason) on failure g {
      return notify-owner(repo, g.reason)
    }
  }

  when review.verdict {         # reject is a valid verdict, not a failure
    "approve": return open-pr(repo, "Onboard {repo} to CodeSentinel")
    "revise":  fail "needs revision: {review.notes}"
    "reject":  fail "rejected: {review.notes}"
  }
} on failure f {
  # Whatever escapes the flow. Logging does not recover, so the failure still propagates.
  when f.kind {
    "timeout": print "{repo}: {f.step} timed out"
    else:      print "{repo}: {f.step} failed: {f.reason}"
  }
}

for each repo in repos {
  onboard(repo) on failure f {  # skip this repo and keep the batch going
    print "{repo} skipped ({f.kind}): {f.reason}"
    next
  }
}
```

Where the failure rules of §6 appear in this example:

- **Implicit failure:** no unit declares one; `preflight`, `build` and every other call can fail, and the plain calls simply propagate.
- **Definition-level fallback:** `review-change` names `backup-review`, which must meet the same `Review` contract.
- **Call-site route:** `review-change(...) on failure` returns a different `Outcome` instead of a `Review`.
- **Recovery with its own policy:** `queue-manual-review` has its own `on failure`.
- **Rejoining the sequence:** `collect-facts(...) on failure: recover with cached-facts(repo)` substitutes a file and continues.
- **Flow-level handler:** the trailing `on failure` on `onboard` handles anything that escapes, branching with `when f.kind`. It only logs, so the failure still propagates to the caller.
- **Loop handler:** `onboard(repo) on failure ... next` lets the batch continue.
- **Inspect-only failure:** handlers read `f.kind`, `f.step` and `f.reason`; no handler passes `f` on.

A linear workflow stays as short as today (shaped after `workflows/bisupdate`). Its install step also shows `next` and `done` in a retry loop:

```ash
use "npm-install.ash"

input workspace: text
app = "bispricingapp"

print "Starting bisupdate for {workspace}, project {app}"
do @init.md
do "Update library versions in package.json for {app} and switch the build to Vite. Edit files only." with opencode
npm-install(app)
do @pf6-shell-migration.md
do @react19-migration.md
```

```ash
# npm-install.ash
input app: text

code install(app: text) {
  run "powershell -File scripts/install-fresh-libraries.ps1 -ProjectPath C:/Apps/AgentsFarm/vulnerabilities/{app}"
}

up to 3 times {
  install(app) on failure f {
    print "install failed for {app}: {f.reason}"
    do @retry-install-fix.md   # a task repairs the cause; a failure in here goes outward
    next                        # counts as an attempt, then tries again
  }
  done                          # install succeeded
} otherwise: install(app)       # last attempt, no handler: a failure here reaches the caller
```

## 3. Types

| Type | Values |
| --- | --- |
| `text`, `number`, `bool` | as usual |
| `file`, `dir` | a path to an existing file or directory, checked at the boundary |
| `nothing` | no value; the result type of a unit that returns nothing (may be omitted) |
| `T[]` | an ordered list |
| `{ name: T; other?: T }` | an object type literal; fields are required unless marked `?` |
| `"a" \| "b" \| "c"` | a union; a union of string literals is a closed set, the type of a **signal** (named types may also be unioned) |
| `Name` | a named type declared with `type` or `interface` |

Types follow TypeScript's `type` / `interface` shape: `interface` declares a record type, and `type` declares an alias or a union. For example:

```ash
type Tier = "architectural" | "component" | "leaf"

interface Plan {
  module: text          # /^[a-z][a-z0-9-]*$/
  tier: Tier
  config: file          # /\.json$/
  notes?: text
}

type Finding = like @samples/finding.json
```

- Records are structural. Fields not in the type are not visible to the flow, but the raw payload is kept in events, so drift between a contract and what actually crosses it stays visible.
- An optional field reads as `nothing` when absent. It can be interpolated or tested with `is empty` / `is not empty`; it can be used where a `T` is required only inside a branch that has tested it as not empty.
- Union members are either named types or quoted string literals. A `Name` (leading capital) refers to a declared named type; a quoted string such as `"retry"` is a set member. A union of string literals forms a closed set, and its members are valid only inside a union, a quoted `when` arm, an `is` comparison or a record literal of a known type.
- A trailing `# /regex/` comment on a field declaration is a validation rule. The regex is compiled at load time and matches as written; to require a whole-value match, anchor it with `^` and `$` (as in the examples). It is allowed on `text`, `file` and `dir` fields; using it on any other field type is a static error. A present field that does not match is an `invalid` contract violation, reported with the field path; an absent optional field skips its rule. Any other trailing comment is ignored as usual.
- Field validation rules travel with the type, so they are checked whenever a value crosses a unit boundary or is returned into a flow, alongside the field's declared type. Types inferred with `like` carry no validation rules until they are written out.
- `type X = like @sample.json` infers a type from a JSON example: objects become records with all fields required, arrays become `T[]` their element type, strings become `text`. `null`, empty arrays and mixed arrays are inference errors that must be written explicitly. It is the cheap start of a contract (§4.5).
- `file` values are passed to agents and code by path, so large content never goes through a command line.
- There is no untyped `any`.

## 4. Units and contracts

A unit declaration is its contract: name, typed inputs, result type and clauses. Contract clauses (in a flow, written before its statements; `eval` and `retry` are written after the closing brace):

| Clause | Meaning | Units |
| --- | --- | --- |
| `purpose "<text>"` | The essence: what the unit promises, in a person's words. Shown in reviews, events and the drawn flow; for tasks it also goes into the instruction. | all |
| `eval [ (name) ] { <condition> }` | Acceptance beyond the type and field rules. By default the name `result` is bound to the unit's result inside `eval`; `eval(x) { ... }` binds it as `x` instead. The inputs are also in scope. A failed condition is a contract violation. `eval` may use only built-in logic (comparisons, `is`, `in`, field access, boolean operators) and may not call a unit, `do` or `run`. | all |
| `within <duration>` | Time bound per attempt (`30s`, `15m`, `2h`). | all |
| `retry <n> [with @file]` | Call again on failure, violation or timeout, up to `n` more times. On tasks, the previous attempt's combined `eval` feedback is passed implicitly to the next attempt; optional `with @file` adds retry instructions (the file may interpolate `{feedback}`). `with @file` is task-only. | code, task |
| `fallback <name>` | After the last unsuccessful attempt, call one named unit with the original arguments. Its result must satisfy the original result type and checks. | code, task |

### 4.1 Code units

```ash
code build(repo: text) -> Build {
  run "python build/build.py {repo}"
  within 20m
}
```

- `run "<command>"` is required. Each `{...}` interpolation is passed as one shell-quoted argument; records and lists are passed as JSON.
- The result comes from stdout, or from `output file "<path>"`. Its format follows the result type: `text` takes the output as is; `file` and `dir` take a path; `nothing` ignores the output; everything else is parsed as JSON. When `output file "<path>"` names the artifact, the result is the `file` value pointing at that path, not the artifact's decoded contents; a later code unit reads the contents explicitly.
- A non-zero exit is a failure of kind `failed`, with the tail of stderr as the reason. A code unit that **assesses** something and finds it lacking exits 0 and returns the assessment as a value (such as `Gate`); a non-zero exit means it could not do its job.

### 4.2 Agent definitions and task units

An `agent` declaration is a static, reusable definition that wraps one CLI-based coding agent target:

```ash
agent opencode {
  cli "opencode"
  args ["run"]
  model "gpt-5"        # optional default
  think "high"         # optional default think effort
}
```

- `cli "<path or command>"` is required and names the coding agent CLI; `args [...]` is an optional fixed argument list; `model "<name>"` and `think "<effort>"` are optional defaults passed through to the CLI adapter. `think` is a free-form string with no enforced enum, since each CLI has its own effort levels.
- One `agent` wraps exactly one target. Several `agent` definitions may coexist, and a task selects one by name with `with <agent>`.
- Agent definitions are not units: they cannot be called, have no contract clauses and do not appear as nodes in the drawn flow. The runtime's CLI adapter maps the instruction, inputs, model and think effort onto the target's invocation and carries the result type back.
- Every named agent is resolved at load time. When `with <agent>` is omitted, the built-in `echo` agent is used: a passthrough target that returns the rendered instruction/output unchanged, useful for tests and dry runs.

A `task` unit declares agentic work under a contract:

```ash
task plan-onboarding(repo: text, facts: file) -> Plan {
  purpose "map the repo onto CodeSentinel tiers and draft its config"
  with opencode
  model "gpt-5-mini"   # optional override
  think "medium"       # optional override
  instruct @prompts/plan.md
  within 15m
} retry 2 with @prompts/retry.md
```

- `instruct "<text>"` or `instruct @file` is required; the file is a template over the unit's inputs.
- `with <agent>` selects the static agent definition; optional `model "<name>"` and `think "<effort>"` override the selected agent's defaults for this task.
- **One declaration, three uses.** The runtime renders the inputs, the result type (field names, closed sets, field validation rules) and the `purpose` into the instruction; it validates what comes back against the type, field rules and `eval`; and the flow can branch on any closed set in the result.
- `eval` checks all its conditions and combines every failed check into the feedback value. On a task retry, that feedback is passed back to the agent implicitly on the next attempt; optional `retry n with @file` adds extra retry instructions to that feedback.
- Every task call has an implicit outcome: the agent either delivers a result or declares that it could not, with a reason. A declared inability becomes a `failed` failure, so the flow only ever sees a value of the result type or a failure.
- **Gateway requirement.** Whatever CLI transport is used (flags, stdin, structured output, a file), the gateway must carry the rendered result type to the target and bring back either a value or a declared failure with a reason. The transport mapping lives in the CLI adapter, not in the language.
- A task whose work is an effect (such as editing files) may return `nothing` or a typed summary of what it changed. The contract cannot see the effect itself; the flow validates it with a following deterministic step (such as a build), as in the build loop in §2.

### 4.3 Flow units

```ash
flow onboard(repo: text) -> Outcome {
  ...
  return open-pr(repo, "Onboard {repo} to CodeSentinel")
}
```

- A flow has the same contract shape as a code or task unit (inputs, result type, `purpose`, `eval`, `within`), so a flow can be called wherever a unit can. It has no `retry`, since running a flow again repeats its effects; repetition is written in the calling flow.
- A flow whose result type is not `nothing` must return a matching value on every successful path. A failure can always propagate instead. An optional `on failure` after the closing brace handles failures for the whole flow (§6).
- In v0, only flows contain call statements. A `fallback` on a code or task definition names an alternative the runtime may invoke; it is not a recovery block inside the unit. Calling declared units from inside a program or task prompt remains open (§13).
- The top-level statements of a file form its **main flow**; its `input` declarations are the main flow's parameters (§8).
- Flows may not call themselves, directly or indirectly, so the drawn flow stays finite.

### 4.4 Inline steps

For one-off steps that do not deserve a declaration:

```ash
do @pf6-shell-migration.md
do "Update library versions in package.json for {app}. Edit files only." with opencode
style = do "Does {repo} still use class components?" -> yes | no
sha = run "git rev-parse HEAD" -> text
```

- `do` is an inline task unit and `run` an inline code unit. Both accept `-> T`; without it the result is `nothing`. `do` also accepts `with <agent>`, `model` and `think` to select an agent and override its defaults; when `with` is omitted the built-in `echo` agent is used.
- Inline steps have no retry or fallback and get a default time bound. Their call sites can still use `on failure`. Promote an inline step to a declared unit when the policy should travel with it.

### 4.5 Producing contracts

A contract can start cheap and tighten as knowledge settles:

1. Start from an example: `type Plan = like @samples/plan.json`, or an inline `do ... -> T`.
2. Tighten: write the `interface` explicitly (or use a `type` alias for a union), use closed sets for anything the flow branches on, mark optional parts with `?`, add `# /regex/` field validation rules where a pattern captures a criterion, and add an `eval` block for the remaining criteria a type cannot express.
3. Keep the essence in `purpose`. A task can draft the form; the purpose is what a person signs off.

Tooling outside the language may draft types, regex rules and `eval` blocks from samples and from violations recorded in events.

## 5. Flow control

### 5.1 Bindings and sequence

- Statements run in order.
- `name = <expression>` binds a value. A name is bound once per scope; a loop body gets a fresh scope on each pass.
- `print "<text>"` emits a log event.
- Every construct with a body takes either `: statement` (one statement) or `{ ... }` (a block).

### 5.2 Choice

```ash
if not gate.ok: fail "preflight: {gate.reason}"

if findings is empty: print "nothing to fix"
else if "critical" in levels: escalate(repo, findings)
else {
  for each finding in findings: fix-finding(repo, finding)
}

when review.verdict {
  "approve": open-pr(repo, "Onboard {repo}")
  "revise":  rework(repo, review.notes)
  "reject":  fail "rejected: {review.notes}"
}
```

- `when` branches on a closed set and must cover every member, or end with `else`; this is checked before the run.
- `when` is how judgement enters the flow: a task returns a signal, and the flow decides what happens next.

### 5.3 Repetition

```ash
for each finding in findings: fix-finding(repo, finding)

outcomes = for each repo in repos: onboard(repo)

up to 3 times {
  b = build(repo)
  if b.passed: done
  fix-build(repo, b.log)
} otherwise: fail "build still failing after 3 fixes"
```

- `for each x in <list>` runs its body once per element. When the body is a single call, the loop can be bound, and its value is the list of results.
- `up to n times` repeats its body at most n times.
- `done` leaves the innermost loop. `otherwise` runs only if `up to` ran out without `done`.
- `next` skips the remainder of the current iteration. In `up to`, that iteration counts toward the bound. A collecting `for each` cannot skip a result slot.
- There is no unbounded loop.

### 5.4 Ending a flow

- `return <expression>` ends the flow with its result, whose type must match the flow's result type. A flow that returns `nothing` can use a bare `return` or finish its normal body.
- `fail "<reason>"` ends the flow with a failure of kind `failed`, so a gate is one line.

## 6. Failures

Every code, task and flow call either delivers its declared result or raises a failure. This is implicit: there is no per-unit exception declaration and no `error` field to add to each result type. A failure is an event in the flow, not a result value (notes §2.1). For example, `reject` is a valid review verdict; inability to perform the review is a failure.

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
| `failed` | a code unit exits non-zero; a task reports that it could not do the work; a `fail` statement runs |
| `invalid` | a result does not match its type, a field validation rule or an `eval` block, including a signal outside its declared set |
| `timeout` | a `within` bound is exceeded |

**At the definition: keep the original promise.** A code or task unit attempts its work, uses any declared retries, then invokes its named fallback once if still unsuccessful. In §2, `backup-review` must produce a conforming `Review`; queuing a person to review later would not fulfill that contract. A conforming `reject` never triggers the fallback. If the fallback also fails, that failure reaches the caller; the earlier attempts remain visible in events.

**At the call site: choose a different route.** A call may have one `on failure [name]` clause. It runs only if the callee cannot deliver a result after its own recovery policy. For example, suppose `queue-manual-review` and `record-verdict` both return an `Outcome`:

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

Here `return` exits `route-review` with an `Outcome`; it does not bind `review` or fall through to `record-verdict`. To rejoin the sequence at the failed call instead, use `recover with <value>` in its handler: the replacement must pass that call's result type and `eval`. A loop handler can take an explicit `next` or `done` instead (§5.3).

**At the flow boundary: handle what escapes.** An unresolved failure stops the sequence. The flow's optional trailing `on failure` can return a result that satisfies the flow's contract. Simply reaching the end of either kind of handler, even after logging, propagates the original failure. A new failure inside a handler goes outward, not back into that handler. Thus a failure to queue the manual review in this example is logged by `route-review` and propagates to its caller. At the top level, an unhandled failure ends the run with a non-zero exit.

Use `when f.kind` inside a handler for different responses to the **same** failure. If a recovery call needs its **own** policy, attach `on failure` to that call. To give several sequential calls one shared handler, group them in a named flow; no `try` block is needed.

The failure name is inspect-only: its fields can be read, logged or used to choose a route, but the failure itself cannot be copied, passed as an argument or returned. Aborting a run from outside is a control action, not a failure, and cannot be handled.

## 7. Expressions and text

- Literals: `"text"`, `42`, `true`, `false`, `[a, b]`, `{ field: value }`.
- Access: `name`, `name.field`. Calls: `unit(a, b)`, or with named arguments `unit(repo: r)`.
- Conditions: a `bool` value, or a comparison: `is`, `is not`, `<`, `<=`, `>`, `>=` (numbers), `is empty`, `is not empty` (text, lists, `nothing`), `in` (list membership), combined with `and`, `or`, `not` and parentheses. Nothing else.
- Text: `"..."` with `{expression}` interpolation, and `"""..."""` for multi-line text. `{{` is a literal brace. Records and lists render as JSON, `file` and `dir` as paths, set members as their word, `nothing` as empty.
- `@path` refers to a file relative to the declaring file; it is used for instructions and samples.
- Names may contain `-` (`fix-build`), since there is no arithmetic. `#` starts a comment; on a field declaration a trailing `# /regex/` comment is a field validation rule (§3).

## 8. Inputs and modules

```ash
use "units/bitbucket.ash"
use "npm-install.ash"

input repos: text[]
input app: text = "bispricingapp"
```

- `input` declares a parameter of the main flow, with an optional default. Values come from the command line or a JSON file and are checked against their types before the run starts. This replaces `CTX`.
- `use` imports the declarations of another file (types, agents, units, flows). The imported file's main flow is callable as a flow named after the file (`npm-install(app)`), with its inputs as parameters.
- Name clashes are errors.

## 9. Runtime model

- **Steps.** Every unit call and every control statement is a step, with a stable id derived from its file, flow and position.
- **Events.** The runtime emits run start/end, step start/end, call start/end (unit, kind, typed inputs and result, with files as references), contract violations (with the attempt number), retries, fallback calls, the branch or failure handler taken, failures and prints. Recovery does not erase the failed attempt.
- **Control.** A run can be paused before its next step, resumed and aborted, and its bindings can be inspected.
- **Resume.** After each completed step the runtime saves the position and the bindings. Every type is serializable by construction, so a failed or interrupted run can resume from the first incomplete step. Execution is at least once: a unit call interrupted before its completion was saved is run again, so its effects may happen twice (§13). A run is pinned to the source and contracts it started with; resuming after they change is refused unless forced.
- **Graph.** Because units are resolved at load time, control flow is static, loops are bounded and flows cannot recurse, the syntax tree maps directly to a graph: unit nodes marked code, task or flow; sequence edges; labelled branches; bounded loops; nested sub-flows; failure edges. The same graph can show live state from events.

## 10. Static checks

Run before execution (for example `ash check`). Each error carries a line, a column and the expected form, so an agent writing a flow can correct it in a loop.

- Syntax.
- Names: bindings, units, agents, types and set members resolve; no use before binding; no rebinding within a scope.
- Types: arguments, results, field access, comparisons, interpolation and `return`; optional fields used as `T` only after a not-empty test.
- Field validation: `# /regex/` rules are accepted only on `text`, `file` and `dir` fields; each regex must compile, and values crossing a boundary are checked against the field's type and rule.
- Every `when` covers its set or has an `else`.
- An `eval` block contains only built-in logic; `do`, `run` and unit calls are not allowed inside it. An agent name is not callable as a unit.
- A non-`nothing` flow returns its declared type on every successful path, including recovery. `recover with` is valid only in a call-site handler and must match the protected call's result type. A failed binding is not in scope in its handler.
- `done` and `next` target an enclosing loop in the same flow. `next` cannot skip an element of a collecting loop. A handler's failure record cannot be copied, passed or returned.
- A code or task definition names at most one fallback. Its inputs must accept the original arguments and its result type must be compatible. Statically resolved calls, including fallback edges, cannot form a cycle.
- Agent definitions are complete: `cli` is required; `args`, `model` and `think`, when present, are well-formed. Every `with` resolves to a declared agent; omitting `with` uses the built-in `echo` agent.
- Declarations are complete: `run` for code, `instruct` for tasks.
- Warning: a task unit without `purpose`.

## 11. Excluded on purpose

- Arithmetic, and string or list functions.
- Mutable variables, `while`, recursion.
- Dynamic unit names, code embedded in other languages.
- Direct file, network or process access outside units.
- An untyped `any`.

If something cannot be expressed with the constructs above, it belongs in a unit. Pressure to remove items from this list is the drift toward a general-purpose language that notes §7.3 warns about.

## 12. Traceability

| Need (notes) | Construct |
| --- | --- |
| E1: 5–6 gates nested as `if` | one-line `if ...: fail ...`; unhandled failures propagate |
| E2: script failure not detectable | non-zero exit is a `failed` failure; assessments are typed values |
| E3: retry with the validation error unrolled by hand | `retry n` + implicit combined `eval` feedback in the task contract |
| E4: typed task result could not reach the next script | typed bindings passed as arguments; records passed as JSON |
| E5: multi-repo loop needed a Python driver | flows with parameters; `for each` |
| E6: rerun from scratch after a failure | saved step state and resume (at least once; effect safety is open) |
| E7: typed result not exposed by the bridge | **partly:** contract rendered into the instruction and validated by the runtime; the gateway requirement is stated (§4.2), but the bridge does not meet it yet |
| E8: large context passed as a file path | `file` type, passed by path |
| Typed data (§4.1) | §3, §10 |
| Signals (§2.1) | closed sets and exhaustive `when` |
| Producing contracts (§3.1) | `= like @sample`, `# /regex/` field rules, `eval`, `purpose`, §4.5 |
| Analyzable, drawable, controllable DSL (§7.3) | §9, §10, §11 |

## 13. Open questions

- **Parallelism:** is something like `for each ... up to 4 at once` needed? Add it only if real flows need it.
- **People in the flow:** should waiting for a person (an approval, a choice) be a fourth unit kind with the same contract shape?
- **Agent sessions:** are task calls isolated, which keeps contracts clean, or can a flow keep one CLI agent session across calls, as today's ash does?
- **Side effects and resume:** should a unit declare whether it is safe to run again (or take an idempotency key) before resume replays it?
- **Checking effects:** `eval` is deterministic and cannot call units, so it cannot verify an effectful task's output; should a restricted `run`-only `eval` be allowed (such as `eval { build(repo).passed }`) to verify effects deterministically and retry with eval feedback?
- **Calls from inside units:** a tool or SDK through which a code or task unit calls a declared unit under the same contract and events, to reach the any-depth nesting in notes §2.1.
- **Open content:** are `text` and `file` enough for open content, or is an open record or `json` type needed?
- **Signals with data:** is a closed set plus record fields enough, or are variants (such as `revise(notes)`) needed?
- **Essence review:** is `purpose` enough, or should a contract record who reviewed it and when?
- **Contract versions:** how a contract's versions are tracked as it tightens from `= like @sample`.
- **Gateway:** how today's bridge is brought up to the gateway requirement in §4.2 (E7).
- **Step labels:** are named steps needed for a readable graph and ids that survive edits?
- **Cost bounds:** tokens or money besides time in `within`.
- **Loop results:** should a loop be able to carry a value out (such as `done with b`)?
- **Migration:** the path from the current ash.

## Appendix: grammar sketch

```ebnf
file           = { use | input | type-decl | interface-decl | agent-decl | unit-decl | statement } ;
use            = "use" string ;
input          = "input" name ":" type [ "=" expr ] ;
type-decl      = "type" Name "=" ( type | "like" fileref ) ;
interface-decl = "interface" Name "{" { field } "}" ;
type           = type-atom { "|" type-atom } ;
type-atom      = "text" | "number" | "bool" | "file" | "dir" | "nothing"
               | object-type | Name | string | type-atom "[" "]" ;
object-type    = "{" [ field { ( ";" | "," ) field } [ ";" | "," ] ] "}" ;
field          = name [ "?" ] ":" type [ regex-rule ] ;
regex-rule     = "#" "/" regex "/" ;
signature      = name "(" [ param { "," param } ] ")" [ "->" type ] ;
param          = name ":" type ;
agent-decl     = "agent" name "{" { "cli" string | "args" "[" [ string { "," string } ] "]" | "model" string | "think" string } "}" ;
eval-clause  = "eval" [ "(" name ")" ] "{" { cond } "}" ;
retry-clause = "retry" int [ "with" fileref ] ;
unit-decl    = "code" signature "{" { contract | fallback | "run" string | "output" ( "stdout" | "file" string ) } "}" { eval-clause | "retry" int }
             | "task" signature "{" { contract | fallback | "instruct" ( string | fileref ) | "with" name | "model" string | "think" string } "}" { eval-clause | retry-clause }
             | "flow" signature "{" { contract } { statement } "}" { eval-clause } [ handler ] ;
fallback     = "fallback" name ;
handler      = "on failure" [ name ] body ;
contract     = "purpose" string | "within" duration ;
statement    = [ name "=" | "return" ] invocation [ handler ]
             | [ name "=" | "return" ] value | "return"
             | "print" string | "fail" string | "done" | "next" | "recover with" expr
             | "if" cond body { "else if" cond body } [ "else" body ]
             | "when" expr "{" { string body } [ "else" body ] "}"
             | [ name "=" ] "for each" name "in" expr body
             | "up to" int "times" body [ "otherwise" body ] ;
body         = ":" statement | "{" { statement } "}" ;
cond         = cond ( "and" | "or" ) cond | "not" cond | "(" cond ")"
             | expr ( "is" | "is not" | "<" | "<=" | ">" | ">=" | "in" ) expr
             | expr ( "is empty" | "is not empty" )
             | expr ;                                    (* a bool *)
expr         = invocation | value ;
invocation   = call | inline ;
value        = literal | name { "." name } ;
call         = name "(" [ arg { "," arg } ] ")" ;
arg          = [ name ":" ] expr ;
inline       = "do" ( string | fileref ) [ "with" name ] [ "model" string ] [ "think" string ] [ "->" type ]
             | "run" string [ "->" type ] ;
```

## Review comments: vision and consistency

**Verdict: the draft fulfills the glue vision at the call site, but not yet at every contract boundary.** The strongest example is `when review.verdict` (§2): the task judges the change, the contract limits its answer to three signals, and the flow decides what each signal does. The reader can follow `"approve": open-pr(...)` without knowing whether the imported step runs code or composes a flow. That is a useful meaning of “natural but lean”: the decision is readable without hiding who makes it.

### Where the boundary still needs work

1. **Keep acceptance independent of the producer (§§4, 7, 13; grammar).** Acceptance is now an `eval` block that may use only built-in logic, so it cannot delegate its decision to an agent. This closes the earlier hole where `check do "Is this acceptable?" -> bool` fit the grammar. An agent's assessment belongs in a task that returns a signal; the `eval` rule that accepts or rejects that signal must not itself ask for judgement.
2. **Producing a contract is less developed than honoring one (§§4.2, 4.5, 10).** A sample can establish that `verdict` is text, but not which verdicts the flow is prepared to act on. That decision is the author's work. Also, §4.2 sends the type and `purpose` to the agent target but does not say whether it sees the `eval` criteria it must satisfy. Show one contract evolving from a sample or a real violation, and distinguish the promise the author reviewed, the criteria communicated to the producer, and what the runtime can actually enforce.
3. **A sequence is drawable; it is not proof of independence (§§2, 5.1, 8, 9).** `apply-plan(repo, plan)` must precede `build(repo)` because both touch the workspace, not because one passes a result to the other. Keep execution order in the diagram; show value dependencies separately. Distinguish the reusable definition (`open-pr`), its call site (the `approve` arm), and an execution of that site (for one repo and attempt). A source-position ID identifies the site, not the execution. A nested flow can be expanded; work hidden inside code or a task is outside the graph and outside v0's boundary guarantee (§4.3).

### Conflicts visible in the examples and rules

| Sections | Finding and consequence |
| --- | --- |
| §§4.5, 5.2, 7 | “Use closed sets for anything the flow branches on” conflicts with valid branches on `gate.ok` and empty lists. Distinguish a task's decision signal from an ordinary typed predicate; testing whether a list is empty needs no verdict type. |
| §§2, 4.2, 5.3 | On the third failed build, `fix-build` runs and `otherwise` reports failure **without building again**. A successful last fix is reported as a failure. The example must either verify every permitted fix or stop before making a fix it will not verify. A `nothing` return certifies neither the edit nor the build. |
| §§2, 3, 4.1 | `collect-facts` promises a `file` and names `facts.json` as `output file`. Is the result the path to that artifact, or should the runtime read the JSON and interpret its contents as a path? Those are different values. Distinguish returning an artifact from decoding a result stored in it. |
| §§4.3, 6, 9 | Flows cannot declare `retry` because repeating effects is unsafe, yet code and task calls can retry after a timeout, and resume may replay either. If `open-pr` creates the PR but its acknowledgement is lost, its return type cannot prevent a duplicate. Repeat safety depends on the operation, not its kind; distinguish permission to repeat from knowing the first attempt did nothing. |
