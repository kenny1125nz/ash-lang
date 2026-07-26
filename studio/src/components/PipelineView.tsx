import { useState } from "react";

export interface PipelineStep {
  actor: string;
  agent: string;
  status: "running" | "passed" | "failed";
  durationMs?: number;
  stdout?: string;
  stderr?: string;
}

interface PipelineViewProps {
  steps: PipelineStep[];
}

export function PipelineView({ steps }: PipelineViewProps) {
  return (
    <div className="pipeline-view">
      {steps.length === 0 && (
        <div className="pipeline-empty">No actor steps available</div>
      )}
      {steps.map((step, i) => (
        <PipelineStepRow key={step.actor + i} step={step} />
      ))}
    </div>
  );
}

function PipelineStepRow({ step }: { step: PipelineStep }) {
  const [showStdout, setShowStdout] = useState(false);
  const [showStderr, setShowStderr] = useState(
    step.status === "failed" && !!step.stderr
  );

  const statusIcon =
    step.status === "passed" ? "✓" : step.status === "failed" ? "✗" : "⟳";
  const durationStr =
    step.durationMs !== undefined ? formatMs(step.durationMs) : "—";

  return (
    <div className={`pipeline-step pipeline-step--${step.status}`}>
      <div className="pipeline-step-header">
        <span className="pipeline-step-icon">{statusIcon}</span>
        <span className="pipeline-step-actor">{step.actor}</span>
        <span className="pipeline-step-agent">{step.agent}</span>
        <span className="pipeline-step-duration">{durationStr}</span>
        {step.stdout && (
          <button
            className="pipeline-toggle"
            onClick={() => {
              setShowStdout(!showStdout);
              if (!showStdout) setShowStderr(false);
            }}
          >
            {showStdout ? "hide stdout" : "stdout"}
          </button>
        )}
        {step.stderr && (
          <button
            className="pipeline-toggle"
            onClick={() => {
              setShowStderr(!showStderr);
              if (!showStderr) setShowStdout(false);
            }}
          >
            {showStderr ? "hide stderr" : "stderr"}
          </button>
        )}
      </div>
      {showStdout && step.stdout && (
        <pre className="pipeline-output">{step.stdout}</pre>
      )}
      {showStderr && step.stderr && (
        <pre className="pipeline-output pipeline-output--stderr">{step.stderr}</pre>
      )}
    </div>
  );
}

function formatMs(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  const s = ms / 1000;
  if (s < 60) return `${s.toFixed(1)}s`;
  const m = Math.floor(s / 60);
  const secs = Math.round(s % 60);
  return `${m}m ${secs}s`;
}
