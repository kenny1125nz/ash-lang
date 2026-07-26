import { useEffect, useState } from "react";

interface WorkingOverlayProps {
  timeout: number;
  onTimeout: () => void;
}

export function WorkingOverlay({ timeout, onTimeout }: WorkingOverlayProps) {
  const [timedOut, setTimedOut] = useState(false);

  useEffect(() => {
    const timer = setTimeout(() => {
      setTimedOut(true);
      onTimeout();
    }, timeout);
    return () => clearTimeout(timer);
  }, [timeout, onTimeout]);

  if (timedOut) {
    return (
      <div className="working-overlay working-overlay--timeout">
        <span className="working-overlay-text">No response from agent.</span>
      </div>
    );
  }

  return (
    <div className="working-overlay">
      <span className="working-overlay-spinner" />
      <span className="working-overlay-text">Working...</span>
    </div>
  );
}
