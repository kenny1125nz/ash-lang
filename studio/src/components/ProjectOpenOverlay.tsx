import { useState, useRef, useEffect } from "react";

interface OpenResult {
  ok: boolean;
  error?: string;
  barePath?: boolean;
}

interface ProjectOpenOverlayProps {
  onOpen: (path: string) => Promise<OpenResult>;
  onClose: () => void;
  onConfirmBarePath: (path: string) => void;
}

export function ProjectOpenOverlay({
  onOpen,
  onClose,
  onConfirmBarePath,
}: ProjectOpenOverlayProps) {
  const [path, setPath] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const handleSubmit = async () => {
    if (!path.trim()) return;
    setLoading(true);
    setError(null);

    const result = await onOpen(path.trim());
    setLoading(false);

    if (result.barePath) {
      onConfirmBarePath(path.trim());
      return;
    }

    if (result.ok) {
      onClose();
    } else {
      setError(result.error || "Failed to open project");
    }
  };

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Enter") {
      handleSubmit();
    } else if (e.key === "Escape") {
      onClose();
    }
  };

  return (
    <div className="overlay-backdrop" onClick={onClose}>
      <div className="overlay" onClick={(e) => e.stopPropagation()}>
        <h3 className="overlay-title">Open project</h3>
        <p className="overlay-hint">Enter absolute filesystem path:</p>
        <input
          ref={inputRef}
          className="overlay-input"
          type="text"
          value={path}
          onChange={(e) => setPath(e.target.value)}
          onKeyDown={handleKeyDown}
          placeholder="/home/user/my-project"
          disabled={loading}
        />
        {error && <p className="overlay-error">{error}</p>}
        <div className="overlay-actions">
          <button className="btn btn--secondary" onClick={onClose} disabled={loading}>
            Cancel
          </button>
          <button className="btn btn--primary" onClick={handleSubmit} disabled={loading || !path.trim()}>
            {loading ? "Opening..." : "Open"}
          </button>
        </div>
      </div>
    </div>
  );
}
