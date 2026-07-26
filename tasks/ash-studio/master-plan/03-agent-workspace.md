# ash-studio — Agent workspace

## Execution & control

- **Execution recovery via finished-step storage** — persist completed steps so interrupted runs can resume; must account for the actors factor (actor state, step outcomes, partial results).
- **Piped ash script input** — accept ash scripts piped via stdin (e.g. `cat script.ash | ash`), enabling programmatic agent invocation from shell pipelines.

## Director

- **Single-target mode** — allow director to operate on a single target file, or treat an entire folder as one planning unit (master plan at folder granularity).
- **Arbitrary directory targeting** — generalize ash so any folder with `.md` files can be targeted by actors for master-plan creation, scaffolding, refinement, and implementation.

## ash-studio UX

- **Right sidepanel** — introduce a collapsible right panel with tabs:
  - *Agentic Operation History* — chat-style layout showing instructions sent and execution progress (briefed summaries).
  - *ash Processes List* — live list of all running ash instances, with controls to inspect, pause, resume, or terminate each process.
- **Create-new-artifact flow** — VSCode lets you create a file by picking its type from a known, modeled list (e.g. `.ts`, `.json`). ash-studio needs the same: its artifacts are not filesystem files/folders, but ash-domain concepts — **Goal**, **Design**, **Plan**, **Actor**, etc. The flow:
  1. User triggers "New" on the project tree (right-click or shortcut), getting a menu of modeled ash artifact types (analogous to the Windows right-click → New submenu).
  2. Upon selecting a type, a modal opens with a textarea where the user describes the expected content, scope, and structure of the artifact(s) to be drafted.
  3. ash-studio/ashd assembles a well-scoped agent instruction — embedding the ash modeled-artifact concept, the chosen type, and the user's description — and dispatches the coding agent to perform the actual creation. The agent creates; ash-studio never directly touches the filesystem.
- **Project/workspace relation** — one project can host multiple initiatives, each with their own planning documents. Rethink the one-project = one-ash-directory mapping.

## Markdown editor

- **Selected-text editing** — allow selecting text in the markdown editor and instructing an agent to edit only that selection (selected text passed as context).
