interface StatusBarProps {
  projectPath: string | null;
  runningCount: number;
}

export function StatusBar({ projectPath, runningCount }: StatusBarProps) {
  return (
    <div className="status-bar">
      <span className="status-bar-left">
        {projectPath ? labelFromPath(projectPath) : ""}
      </span>
      <span className="status-bar-right">
        {runningCount > 0 ? `${runningCount} running` : "0 running"}
      </span>
    </div>
  );
}

function labelFromPath(path: string): string {
  const parts = path.replace(/\\/g, "/").split("/").filter(Boolean);
  return parts[parts.length - 1] || path;
}
