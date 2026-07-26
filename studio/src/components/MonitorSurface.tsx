import { useMemo } from "react";
import { TreeNode } from "../types";
import { toDirName } from "../path-utils";
import { ASHD_ORIGIN } from "../config";

interface MonitorSurfaceProps {
  selectedNode: TreeNode;
  projectPath: string;
  treeRoot: TreeNode | null;
  onSelect: (path: number[]) => void;
  onRunTask: (path: number[], node: TreeNode) => void;
}

interface LeafEntry {
  path: number[];
  node: TreeNode;
  relPath: string;
}

function collectLeaves(node: TreeNode, path: number[]): LeafEntry[] {
  if (!node.children) return [{ path, node, relPath: "" }];
  const result: LeafEntry[] = [];
  for (let i = 0; i < node.children.length; i++) {
    result.push(...collectLeaves(node.children[i], [...path, i]));
  }
  return result;
}

function buildRelPath(treeRoot: TreeNode, node: TreeNode, path: number[]): string {
  // Find the action-plan branch path by walking from root
  // Then compute the relative path from the branch to the leaf
  const parts: string[] = [];
  let current = treeRoot;
  for (let i = 0; i < path.length; i++) {
    current = current.children![path[i]];
    if (i < path.length - 1) {
      parts.push(toDirName(current.name));
    }
  }
  // The last element is the leaf file
  parts.push(node.name.replace(/\.md$/, ""));
  return parts.join("/");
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
  return 3; // passed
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
  const branchPath: number[] = [];
  const leaves = useMemo(() => collectLeaves(selectedNode, branchPath), [selectedNode]);

  const hasRunning = leaves.some((l) => l.node.status === "running" || l.node.status === "pending");
  const hasRunningOrPending = hasRunning;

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

  const handleRowClick = (path: number[]) => {
    onSelect(path);
  };

  return (
    <div className="monitor-surface">
      {/* Summary bar */}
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
              <span key={x.label} className="monitor-count-item">
                <span className="monitor-count-icon">{x.icon}</span>
                <span>{x.n} {x.label}</span>
              </span>
            ))}
          </span>
        </div>
        <div className="monitor-summary-actions">
          <button
            className="btn btn--small btn--primary"
            onClick={handleRunAll}
            disabled={hasRunning}
          >
            ▶ Run all
          </button>
          {hasRunningOrPending && (
            <button className="btn btn--small" disabled title="Cancel not yet implemented">
              Cancel all
            </button>
          )}
        </div>
      </div>

      {/* Task table */}
      <table className="monitor-table">
        <thead>
          <tr>
            <th>Task name</th>
            <th>Status</th>
            <th>Duration</th>
            <th>Timestamp</th>
          </tr>
        </thead>
        <tbody>
          {sorted.length === 0 && (
            <tr><td colSpan={4} className="monitor-empty">No tasks</td></tr>
          )}
          {sorted.map(({ path, node }) => {
            const lr = node.last_run;
            const dur = lr?.started_at && lr?.finished_at
              ? new Date(lr.finished_at).getTime() - new Date(lr.started_at).getTime()
              : null;
            return (
              <tr key={path.join("-")} className="monitor-row" onClick={() => handleRowClick(path)}>
                <td className="monitor-task-name">{node.name.replace(/\.md$/, "")}</td>
                <td><span className="monitor-status-icon">{statusIcon(node.status)}</span></td>
                <td className="monitor-duration">{formatDuration(dur)}</td>
                <td className="monitor-timestamp">{formatTimestamp(lr?.finished_at || lr?.started_at)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
