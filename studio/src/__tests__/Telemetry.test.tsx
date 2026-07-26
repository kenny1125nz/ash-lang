import { describe, it, expect } from "vitest";
import { parseTelFrame, applyTelEvent, TelemetryEvent } from "../tel-parser";
import { PipelineStep } from "../components/PipelineView";
import { render, screen, fireEvent } from "@testing-library/react";
import { PipelineView } from "../components/PipelineView";

describe("tel-parser", () => {
  it("parses a TEL: AgentCall frame", () => {
    const frame = 'TEL:{"kind":"AgentCall","payload":{"actor":"assess","agent":"echo"}}';
    const event = parseTelFrame(frame);
    expect(event).not.toBeNull();
    expect(event!.kind).toBe("AgentCall");
    expect(event!.payload?.actor).toBe("assess");
    expect(event!.payload?.agent).toBe("echo");
  });

  it("returns null for non-TEL frames", () => {
    expect(parseTelFrame("STA:2:running:/path")).toBeNull();
    expect(parseTelFrame("not a tel frame")).toBeNull();
  });

  it("returns null for malformed TEL JSON", () => {
    expect(parseTelFrame("TEL:{not-json}")).toBeNull();
  });

  it("applies AgentCall to create a running step", () => {
    const event: TelemetryEvent = {
      kind: "AgentCall",
      payload: { actor: "planner", agent: "o1" },
    };
    const result = applyTelEvent([], event);
    expect(result.length).toBe(1);
    expect(result[0].actor).toBe("planner");
    expect(result[0].status).toBe("running");
  });

  it("applies AgentResponse to complete a step with duration", () => {
    const steps: PipelineStep[] = [
      { actor: "assess", agent: "echo", status: "running" },
    ];
    const event: TelemetryEvent = {
      kind: "AgentResponse",
      payload: { actor: "assess", agent: "echo", duration_ms: 2300, stdout: "OK" },
    };
    const result = applyTelEvent(steps, event);
    expect(result[0].status).toBe("passed");
    expect(result[0].durationMs).toBe(2300);
    expect(result[0].stdout).toBe("OK");
  });

  it("applies Error with actor_pipeline source to mark step as failed", () => {
    const steps: PipelineStep[] = [
      { actor: "planner", agent: "o1", status: "running" },
    ];
    const event: TelemetryEvent = {
      kind: "Error",
      source: "actor_pipeline",
      payload: { actor: "planner", agent: "o1", stderr: "RuntimeError: ..." },
    };
    const result = applyTelEvent(steps, event);
    expect(result[0].status).toBe("failed");
    expect(result[0].stderr).toContain("RuntimeError");
  });

  it("creates a new step for AgentResponse with no prior call (mid-connect)", () => {
    const event: TelemetryEvent = {
      kind: "AgentResponse",
      payload: { actor: "late", agent: "echo", duration_ms: 500, stdout: "done" },
    };
    const result = applyTelEvent([], event);
    expect(result.length).toBe(1);
    expect(result[0].status).toBe("passed");
  });
});

describe("PipelineView", () => {
  it("renders steps with correct icon and data", () => {
    const steps: PipelineStep[] = [
      { actor: "assess", agent: "echo", status: "passed", durationMs: 2300, stdout: "OK" },
    ];
    render(<PipelineView steps={steps} />);
    expect(screen.getByText("✓")).toBeTruthy();
    expect(screen.getByText("assess")).toBeTruthy();
    expect(screen.getByText("echo")).toBeTruthy();
  });

  it("shows expand toggles for stdout", () => {
    const steps: PipelineStep[] = [
      { actor: "a", agent: "b", status: "passed", stdout: "output text" },
    ];
    render(<PipelineView steps={steps} />);
    fireEvent.click(screen.getByText("stdout"));
    expect(screen.getByText("output text")).toBeTruthy();
  });

  it("stderr expanded by default for failed step", () => {
    const steps: PipelineStep[] = [
      { actor: "p", agent: "o1", status: "failed", stderr: "Error: fail" },
    ];
    render(<PipelineView steps={steps} />);
    expect(screen.getByText("Error: fail")).toBeTruthy();
  });
});
