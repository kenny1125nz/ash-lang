import { labelFromPath } from "../path-utils";

interface StatusBarProps {
  projectPath: string | null;
  runningCount: number;
  ashdConnected: boolean;
}

export function StatusBar({ projectPath, runningCount, ashdConnected }: StatusBarProps) {
  const statusText = ashdConnected ? "connected" : "reconnecting...";
  const countText = runningCount > 0
    ? `${runningCount} task${runningCount === 1 ? "" : "s"} running`
    : "idle";

  return (
    <div className="status-bar">
      <span className="status-bar-left">
        {projectPath ? labelFromPath(projectPath) : ""}
      </span>
      <span className="status-bar-right">
        <span className="ashd-status">{statusText}</span>
        <span className="refresh-indicator" title="Last refresh">⟳ —</span>
        <span className="running-count">{countText}</span>
      </span>
    </div>
  );
}
