# ash-studio

## Background

Goal definition, design decisions, task decomposition, execution oversight, and quality assessment have always been where software engineering creates the most leverage. They determine whether the right thing gets built, and built well. Coding — translating intent into text — matters, but it is the lower-leverage half of the work.

For most of the profession's history, coding consumed the bulk of an engineer's time and attention, leaving the higher-leverage activities under-served. That was not a choice — it was a bandwidth constraint.

Coding agents are changing that constraint. When given proper context and clear instructions for reasonably scoped tasks, they now deliver acceptable quality on the translation work. Engineers can redirect that freed bandwidth toward what always mattered more: defining goals, making design decisions, decomposing work with care, monitoring execution, and assessing outcomes.

The opportunity is significant.

To seize it, tooling must move up as well. Today's tools were built for file-level work. A tool designed for the plan/decompose/monitor/assess level — where the real leverage lives — is the natural next step.

## Vision

ash-studio is a tool for managing software delivery at the **plan/decompose/monitor/assess** level — not the file level. It is designed for human + AI cooperation throughout the delivery lifecycle, not just during code generation.

The tool surfaces the following aspects of a software initiative:

| Aspect | What it captures | AI help | Human contribution |
|---|---|---|---|
| **Goal** | Problem to solve, idea/solution reasoning, justification, scope, phasing | ~40% — research, counter-arguments, refinement | Vision, conviction, scope decisions |
| **Design** | Major decisions that shape the product, how they support the goal, quality/cost/time tradeoffs | ~30% — enumeration, analysis, tradeoff mapping | Taste, judgement of what matters, final decision |
| **Master implementation plan** | Optimal decomposition accounting for dependencies, uncertainty, granularity | ~50% — decomposition, sequencing, draft plans | Dependency risk assessment, critical path judgement |
| **Action plan** | Per-task definitions with high-signal prompts that support quality agent output | ~60% — task drafting, criteria generation | Prompt precision, acceptance criteria, intent encoding |
| **Execution** | Monitoring and intervention during agent runs (ash engine handles the actual execution) | ~90% — agent execution, status tracking | Intervention on failure, exception handling |
| **Quality** | Non-functional characteristics (ISO 25010-aligned). Exact modelling TBD, but mandatory | ~50% — assessment runs, metric collection | Quality standards, interpretation, sign-off |

### Multi-project management

A single human or team needs to manage multiple projects in parallel, leveraging the throughput of coding agents and the natural dependency boundaries of complex initiatives. This manifests as workspace/project tabs, similar to browser tabs.

### Planning principles

- **Deterministic** — A plan is a commitment, not a suggestion. It should specify concrete steps that can be followed without interpretation. If a plan requires runtime flexibility to succeed, either it is under-specified or it is reaching into territory that should not have been planned yet.
- **Grounded** — Plan from what is known. Acknowledge *known* unknowns explicitly (uncertainty, missing data, pending decisions) — they belong in the plan as markers. *Unknown* unknowns, by definition, cannot be planned for; they surface as progress reveals them, and the plan is reassessed when they do.
- **Risk-aware dependency depth** — Risk compounds across dependency chains. A dependency that is itself dependent on uncertain outcomes multiplies risk with each hop. Prefer shallow dependency trees: commit to detail only when the foundations beneath a task have solidified. If a critical-path item carries deep unresolved dependencies, question the plan — not the item.

### Rolling plan model

The three principles together demand a *rolling plan* — a plan that is never finished, only current. Detail is earned by proximity; speculation is deferred. The studio must model this as a first-class concept, supporting continuous reassessment as unknowns resolve and foundations solidify. The exact mechanics are undetermined, but the principles define the boundaries: deterministic where committed, honest about unknowns, and shallow in dependency depth.

## What needs to be built

### Core studio

A tool providing:

- **Workspace/tab system** — one tab per project or task tree; multiple tabs open concurrently
- **Goal** — a container (folder) of numbered markdown files capturing problem, solution reasoning, scope, and phasing
- **Design** — a container (folder) of numbered markdown files capturing architectural decisions, rationale, and tradeoffs
- **Master implementation plan** — a container (folder) of numbered markdown files for decomposition, sequencing, and dependency mapping
- **Action plan** — a tree structure representing task decomposition, where each leaf node is a markdown surface defining a specific task with its prompt and acceptance criteria
- **Monitor/Control** — execution oversight and intervention. Surfaced either as a dedicated panel or embedded as node-level status and operation options on the action plan tree (or both). Consumes ash telemetry events.
- **Quality framework** — pluggable assessment dimensions; surface scores, regressions, trends
- **Actors** — a top-level container of numbered markdown files, each defining an actor (a pipeline step). An `actors/` directory may also appear inside any aspect container as an inline override that supplements or replaces the top-level actor sets for that specific container.

### Actors

Actors are pipeline steps that operate over an aspect container — assessing, reworking, or enforcing conventions on its files. Actors are defined as numbered markdown files.

Actors are managed as a first-class, top-level aspect in the project tree — siblings to Goal, Design, etc. From there, the studio manages creating, composing, and assigning actors to aspect containers. An `actors/` subdirectory may also appear inside any individual aspect container for inline overrides that apply only to that container — these are exception cases, not the primary mechanism.

### Human-AI cooperative editing

Editing is coding-agent-driven, so the studio does not need rich editing widgets. The interaction model is a markdown viewer with human-AI cooperation at the **section level**:

1. The markdown is rendered with sections and sub-sections as selectable regions.
2. Human selects a section, a floating input box collects instructions or feedback scoped to that selection.
3. Instructions are sent to the coding agent, which edits the markdown file directly.
4. The result is reflected in the viewer — no diff, no accept/reject flow. Changes land inline.
5. Further adjustment instructions can be iterated until the section meets the bar.

This applies uniformly across goals, designs, master plans, action plans — the content differs but the interaction is the same: select, instruct, see the result.

### Integration points with ash

- Discover and render actor pipelines defined in task trees
- Consume telemetry events (`AgentCall`, `AgentResponse`, `Error`) emitted by the pipeline executor to populate status on action plan tree nodes
- Trigger ash runs and stream results back via ashd

### Execution model

- The studio operates as a thin client — all backend logic is delegated to ashd
- The studio never reaches into ash or ashd internals; it operates at the plan/task/telemetry boundary

### Non-functional quality

Modelling TBD, but the framework must eventually support:
- ISO 25010 categories as assessable dimensions
- Per-task, per-release, and trend-level scoring
- Integration with assessment actors (e.g. an actor that runs tests and produces structured findings)
