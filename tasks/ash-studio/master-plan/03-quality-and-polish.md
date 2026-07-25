# ash-studio — Quality & Polish (deferred)

Detailed planning deferred until `02-operations` stabilizes and data models solidify.

---

## Placeholder concerns

These depend on data models and ashd capabilities not yet available. They are listed here to be picked up when `02-operations` completes and the necessary foundations are in place.

- **Quality framework architecture** — actors produce structured output, ashd stores scores, studio renders. Architecture to be decided when core studio is functional.
- **Quality dashboard** — dimension list, per-task drill-down, time-series sparklines. Depends on quality data model.
- **Monitor surface filtering + history** — filtering controls, batch operations, historical run browsing. Depends on telemetry storage and query patterns.
- **Bulk operations** — multi-select run/cancel across multiple tasks. Depends on monitor surface and execution infrastructure.
- **Lifecycle metadata** — aspect labels (draft, review, finalized), state transitions. Depends on ashd persistence mechanism.
- **Stale detection** — file-out-of-date indicators. Depends on file-watching implementation.
- **Codebase representation** — source code in or alongside the project tree. Open question from UI/UX design.
- **Accessibility audit + screen reader support** — to be evaluated once frontend framework is selected.
- **PWA manifest + service worker finalization** — polish for production deployment.
