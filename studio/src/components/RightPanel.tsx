import { useState } from "react";

export interface HistoryEntry {
  id: string;
  instruction: string;
  filePath: string;
  actor?: string;
  timestamp: string;
  outcome: "passed" | "failed" | "running";
  duration?: number;
  steps?: { name: string; status: string; duration?: number }[];
  output?: string;
}

export interface ProcessEntry {
  id: string;
  taskId: string;
  status: "running" | "paused";
  targetFile?: string;
  targetActor?: string;
}

interface RightPanelProps {
  history: HistoryEntry[];
  processes: ProcessEntry[];
  collapsed: boolean;
  onToggleCollapse: () => void;
  onInspect: (taskId: string) => void;
  onPause: (taskId: string) => void;
  onResume: (taskId: string) => void;
  onTerminate: (taskId: string) => void;
}

function formatTimestamp(iso: string): string {
  const d = new Date(iso);
  return d.toLocaleString(undefined, {
    month: "short", day: "numeric",
    hour: "2-digit", minute: "2-digit",
  });
}

function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  const s = Math.floor(ms / 1000);
  if (s < 60) return `${s}s`;
  return `${Math.floor(s / 60)}m ${s % 60}s`;
}

interface HistoryEntryRowProps {
  entry: HistoryEntry;
}

function HistoryEntryRow({ entry }: HistoryEntryRowProps) {
  const [expanded, setExpanded] = useState(false);
  const outcomeIcons: Record<string, string> = { passed: "✓", failed: "✗", running: "⟳" };
  const outcomeClasses: Record<string, string> = {
    passed: "right-history-outcome--passed",
    failed: "right-history-outcome--failed",
    running: "right-history-outcome--running",
  };

  return (
    <div className="right-history-entry" data-testid={`history-entry-${entry.id}`}>
      <div className="right-history-header" onClick={() => setExpanded(!expanded)}>
        <span className={`right-history-outcome ${outcomeClasses[entry.outcome] || ""}`}>
          {outcomeIcons[entry.outcome] || "○"}
        </span>
        <span className="right-history-instruction">{entry.instruction}</span>
        <span className="right-history-expand">{expanded ? "−" : "+"}</span>
      </div>
      <div className="right-history-meta">
        <span className="right-history-file">{entry.filePath}</span>
        {entry.actor && <span className="right-history-actor">{entry.actor}</span>}
        <span className="right-history-time">{formatTimestamp(entry.timestamp)}</span>
        {entry.duration !== undefined && (
          <span className="right-history-duration">{formatDuration(entry.duration)}</span>
        )}
      </div>
      {expanded && entry.steps && entry.steps.length > 0 && (
        <div className="right-history-steps">
          {entry.steps.map((step, i) => (
            <div key={i} className="right-history-step">
              <span className="right-history-step-icon">
                {step.status === "passed" ? "✓" : step.status === "failed" ? "✗" : "⟳"}
              </span>
              <span className="right-history-step-name">{step.name}</span>
              {step.duration !== undefined && (
                <span className="right-history-step-duration">{formatDuration(step.duration)}</span>
              )}
            </div>
          ))}
        </div>
      )}
      {expanded && entry.output && (
        <pre className="right-history-output">{entry.output}</pre>
      )}
    </div>
  );
}

export function RightPanel({
  history,
  processes,
  collapsed,
  onToggleCollapse,
  onInspect,
  onPause,
  onResume,
  onTerminate,
}: RightPanelProps) {
  const [activeTab, setActiveTab] = useState<"history" | "processes">("history");

  if (collapsed) return null;

  return (
    <div className="right-panel">
      <div className="right-panel-header">
        <button className="right-panel-close" onClick={onToggleCollapse} title="Close panel">✕</button>
      </div>
      <div className="right-panel-tabs">
        <button
          className={`right-panel-tab ${activeTab === "history" ? "right-panel-tab--active" : ""}`}
          onClick={() => setActiveTab("history")}
        >
          History
        </button>
        <button
          className={`right-panel-tab ${activeTab === "processes" ? "right-panel-tab--active" : ""}`}
          onClick={() => setActiveTab("processes")}
        >
          Processes{processes.length > 0 && ` (${processes.length})`}
        </button>
      </div>
      <div className="right-panel-content">
        {activeTab === "history" && (
          <div className="right-panel-list">
            {history.length === 0 && (
              <div className="right-panel-empty">No history yet</div>
            )}
            {history.map((entry) => (
              <HistoryEntryRow key={entry.id} entry={entry} />
            ))}
          </div>
        )}
        {activeTab === "processes" && (
          <div className="right-panel-list">
            {processes.length === 0 && (
              <div className="right-panel-empty">No running processes</div>
            )}
            {processes.map((proc) => (
              <div key={proc.id} className="right-process-entry" data-testid={`process-entry-${proc.id}`}>
                <div className="right-process-header">
                  <span className={`right-process-status right-process-status--${proc.status}`}>
                    {proc.status === "running" ? "▶" : "⏸"}
                  </span>
                  <span className="right-process-taskid">{proc.taskId}</span>
                </div>
                <div className="right-process-meta">
                  {proc.targetFile && <span className="right-process-file">{proc.targetFile}</span>}
                  {proc.targetActor && <span className="right-process-actor">{proc.targetActor}</span>}
                </div>
                <div className="right-process-controls">
                  <button className="btn btn--small" onClick={() => onInspect(proc.taskId)} title="Inspect">
                    Inspect
                  </button>
                  {proc.status === "running" ? (
                    <button className="btn btn--small" onClick={() => onPause(proc.taskId)} title="Pause">
                      Pause
                    </button>
                  ) : (
                    <button className="btn btn--small" onClick={() => onResume(proc.taskId)} title="Resume">
                      Resume
                    </button>
                  )}
                  <button
                    className="btn btn--small"
                    onClick={() => onTerminate(proc.taskId)}
                    title="Terminate"
                  >
                    Terminate
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
