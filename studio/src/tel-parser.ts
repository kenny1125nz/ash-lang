import { PipelineStep } from "./components/PipelineView";

export interface TelemetryEvent {
  kind: string;
  timestamp?: number;
  source?: string;
  payload?: {
    actor?: string;
    agent?: string;
    duration_ms?: number;
    exit_code?: number;
    stdout?: string;
    stderr?: string;
    leaf?: string;
  };
}

export function parseTelFrame(data: string): TelemetryEvent | null {
  if (!data.startsWith("TEL:")) return null;
  const json = data.slice(4);
  try {
    return JSON.parse(json) as TelemetryEvent;
  } catch {
    return null;
  }
}

export function applyTelEvent(
  steps: PipelineStep[],
  event: TelemetryEvent
): PipelineStep[] {
  const actor = event.payload?.actor;
  if (!actor) return steps;

  if (event.kind === "AgentCall") {
    const existing = steps.find((s) => s.actor === actor && s.status === "running");
    if (existing) return steps;
    return [
      ...steps,
      {
        actor,
        agent: event.payload?.agent || "",
        status: "running",
      },
    ];
  }

  if (event.kind === "AgentResponse") {
    const idx = steps.findIndex((s) => s.actor === actor);
    if (idx >= 0) {
      const updated = [...steps];
      updated[idx] = {
        ...updated[idx],
        status: "passed",
        durationMs: event.payload?.duration_ms,
        stdout: event.payload?.stdout,
        stderr: event.payload?.stderr,
      };
      return updated;
    }
    return [
      ...steps,
      {
        actor,
        agent: event.payload?.agent || "",
        status: "passed",
        durationMs: event.payload?.duration_ms,
        stdout: event.payload?.stdout,
        stderr: event.payload?.stderr,
      },
    ];
  }

  if (event.kind === "Error" && event.source === "actor_pipeline") {
    const idx = steps.findIndex((s) => s.actor === actor);
    if (idx >= 0) {
      const updated = [...steps];
      updated[idx] = {
        ...updated[idx],
        status: "failed",
        stderr: event.payload?.stderr,
      };
      return updated;
    }
    return [
      ...steps,
      {
        actor,
        agent: event.payload?.agent || "",
        status: "failed",
        stderr: event.payload?.stderr,
      },
    ];
  }

  return steps;
}
