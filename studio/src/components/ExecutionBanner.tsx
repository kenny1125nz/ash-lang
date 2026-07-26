interface ExecutionBannerProps {
  status: "pending" | "running" | "passed" | "failed";
  exitCode: number | null;
  duration: number | null;
  stderr: string | null;
}

const STATUS_ICONS: Record<string, string> = {
  pending: "○",
  running: "⟳",
  passed: "✓",
  failed: "✗",
};

function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  const seconds = Math.floor(ms / 1000);
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  return `${minutes}m ${seconds % 60}s`;
}

export function ExecutionBanner({ status, exitCode, duration, stderr }: ExecutionBannerProps) {
  const icon = STATUS_ICONS[status] || "○";
  const durationStr = duration !== null ? formatDuration(duration) : "in progress";

  return (
    <div className={`execution-banner execution-banner--${status}`}>
      <span className="execution-banner-icon">{icon}</span>
      <span className="execution-banner-info">
        <span className="execution-banner-status">{status}</span>
        {exitCode !== null && (
          <span className="execution-banner-exit">exit code {exitCode}</span>
        )}
        <span className="execution-banner-duration">{durationStr}</span>
      </span>
      {status === "failed" && stderr && (
        <pre className="execution-banner-stderr">{stderr}</pre>
      )}
    </div>
  );
}
