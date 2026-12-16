import { useMemo, useState, useEffect, useRef, useCallback } from "react";
import { TreeNode } from "../types";
import { WS_ORIGIN } from "../config";
import { PipelineView, PipelineStep } from "./PipelineView";
import { parseTelFrame, applyTelEvent } from "../tel-parser";
import { toDirName } from "../path-utils";

interface MonitorSurfaceProps {
  selectedNode: TreeNode;
  projectPath: string;
  treeRoot: TreeNode | null;
  onSelect: (path: string) => void;
  onRunTask: (path: string, node: TreeNode) => void;
}

interface LeafEntry {
  path: string;
  node: TreeNode;
}

function collectLeaves(node: TreeNode, prefix: string): LeafEntry[] {
  if (!node.children) return [{ path: prefix, node }];
  const result: LeafEntry[] = [];
  for (const child of node.children) {
    const childPrefix = prefix ? `${prefix}/${toDirName(child.name)}` : toDirName(child.name);
    result.push(...collectLeaves(child, childPrefix));
  }
  return result;
}

function formatDuration(ms: number | null): string {
  if (ms === null) return "—";
  if (ms < 1000) return `${ms}ms`;
  const seconds = Math.floor(ms / 1000);
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  const secs = seconds % 60;
  return `${minutes}m ${secs}s`;
}

function formatTimestamp(iso: string | undefined): string {
  if (!iso) return "—";
  const d = new Date(iso);
  return d.toLocaleString(undefined, {
    month: "short", day: "numeric",
    hour: "2-digit", minute: "2-digit",
  });
}

function statusPriority(status: string | undefined): number {
  if (status === "failed") return 0;
  if (status === "running" || status === "pending") return 1;
  if (status === undefined) return 2;
  return 3;
}

const STATUS_ICONS: Record<string, string> = {
  pending: "⟳",
  running: "⟳",
  passed: "✓",
  failed: "✗",
};

function statusIcon(status: string | undefined): string {
  return status ? STATUS_ICONS[status] || "○" : "○";
}

export function MonitorSurface({ selectedNode, projectPath, treeRoot, onSelect, onRunTask }: MonitorSurfaceProps) {
  const leaves = useMemo(() => collectLeaves(selectedNode, ""), [selectedNode]);

  const hasRunning = leaves.some((l) => l.node.status === "running" || l.node.status === "pending");

  const counts = useMemo(() => {
    const c = { passed: 0, failed: 0, running: 0, pending: 0, undefined: 0 };
    for (const { node } of leaves) {
      if (node.status === "passed") c.passed++;
      else if (node.status === "failed") c.failed++;
      else if (node.status === "running") c.running++;
      else if (node.status === "pending") c.pending++;
      else c.undefined++;
    }
    return c;
  }, [leaves]);

  const sorted = useMemo(() => {
    return [...leaves].sort((a, b) => {
      const pa = statusPriority(a.node.status);
      const pb = statusPriority(b.node.status);
      if (pa !== pb) return pa - pb;
      return a.node.name.localeCompare(b.node.name);
    });
  }, [leaves]);

  const handleRunAll = async () => {
    for (const { path, node } of leaves) {
      await onRunTask(path, node);
    }
  };

  return (
    <div className="monitor-surface">
      <div className="monitor-summary">
        <div className="monitor-summary-left">
          <span className="monitor-branch-name">{selectedNode.name}</span>
          <span className="monitor-counts">
            {[
              { n: counts.failed, icon: "✗", label: "failed" },
              { n: counts.running, icon: "⟳", label: "running" },
              { n: counts.pending, icon: "○", label: "pending" },
              { n: counts.passed, icon: "✓", label: "passed" },
            ].filter((x) => x.n > 0).map((x) => (
              <span key={x.label} className="monitor-count-item" data-status-count={x.label}>
                <span className="monitor-count-icon">{x.icon}</span>
                <span>{x.n} {x.label}</span>
              </span>
            ))}
          </span>
        </div>
        <div className="monitor-summary-actions">
          <button className="btn btn--small btn--primary" onClick={handleRunAll} disabled={hasRunning}>
            ▶ Run all
          </button>
          {hasRunning && (
            <button className="btn btn--small" disabled title="Cancel not yet implemented">
              Cancel all
            </button>
          )}
        </div>
      </div>

      <table className="monitor-table">
        <thead>
          <tr>
            <th>Task name</th>
            <th>Status</th>
            <th>Duration</th>
            <th>Timestamp</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {sorted.length === 0 && (
            <tr><td colSpan={5} className="monitor-empty">No tasks</td></tr>
          )}
          {sorted.map(({ path, node }) => (
            <ExpandableTaskRow key={path} path={path} node={node} onSelect={onSelect} projectPath={projectPath} />
          ))}
        </tbody>
      </table>
    </div>
  );
}

function ExpandableTaskRow({ path, node, onSelect, projectPath }: {
  path: string;
  node: TreeNode;
  onSelect: (path: string) => void;
  projectPath: string;
}) {
  const [expanded, setExpanded] = useState(false);
  const [steps, setSteps] = useState<PipelineStep[]>([]);
  const wsRef = useRef<WebSocket | null>(null);

  const isRunning = node.status === "running";
  const taskId = node.last_run?.task_id;

  useEffect(() => {
    if (expanded && isRunning && taskId && !wsRef.current) {
      const url = `${WS_ORIGIN}/ash/${encodeURIComponent(taskId)}/ws`;
      const ws = new WebSocket(url);
      wsRef.current = ws;

      ws.onmessage = (event) => {
        try {
          const frame = parseTelFrame(event.data);
          if (frame) setSteps((prev) => applyTelEvent(prev, frame));
        } catch {
          // Ignore malformed frames
        }
      };

      ws.onclose = () => {
        wsRef.current = null;
      };
    }
    return () => {
      if (wsRef.current) {
        wsRef.current.close();
        wsRef.current = null;
      }
    };
  }, [expanded, isRunning, taskId]);

  const handleClick = useCallback(() => {
    onSelect(path);
  }, [path, onSelect]);

  const toggleExpand = useCallback(() => {
    setExpanded((v) => !v);
  }, []);

  const icon = statusIcon(node.status);

  return (
    <>
      <tr className="monitor-row" onClick={handleClick}>
        <td className="monitor-task-name">{node.name}</td>
        <td><span className="monitor-status-icon">{icon}</span></td>
        <td className="monitor-duration">{formatDuration(node.last_run?.started_at && node.last_run?.finished_at
          ? new Date(node.last_run.finished_at).getTime() - new Date(node.last_run.started_at).getTime()
          : null)}</td>
        <td className="monitor-timestamp">{formatTimestamp(node.last_run?.started_at)}</td>
        <td>
          {isRunning && (
            <button className="pipeline-toggle" onClick={(e) => { e.stopPropagation(); toggleExpand(); }}>
              {expanded ? "▲" : "▼"}
            </button>
          )}
        </td>
      </tr>
      {expanded && steps.length > 0 && (
        <tr>
          <td colSpan={5} className="monitor-pipeline-cell">
            <PipelineView steps={steps} />
          </td>
        </tr>
      )}
    </>
  );
}
