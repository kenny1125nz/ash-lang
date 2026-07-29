import { useState, useRef, useEffect } from "react";

interface NewArtifactModalProps {
  artifactType: string;
  container: string;
  onClose: () => void;
  onSubmit: (description: string) => Promise<void>;
}

export function NewArtifactModal({ artifactType, container, onClose, onSubmit }: NewArtifactModalProps) {
  const [description, setDescription] = useState("");
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    textareaRef.current?.focus();
  }, []);

  const handleSubmit = async () => {
    if (!description.trim()) return;
    setSending(true);
    setError(null);
    try {
      await onSubmit(description.trim());
      onClose();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Failed to create artifact");
    } finally {
      setSending(false);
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
        <h3 className="overlay-title">New {artifactType}</h3>
        <p className="overlay-hint">
          Describe the {artifactType.toLowerCase()} to create in <code>{container}</code>
        </p>
        <textarea
          ref={textareaRef}
          className="overlay-input"
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          onKeyDown={handleKeyDown}
          placeholder="Describe the content, scope, and structure..."
          disabled={sending}
          rows={5}
          style={{ resize: "vertical", minHeight: "80px" }}
        />
        {error && <p className="overlay-error">{error}</p>}
        <div className="overlay-actions">
          <button className="btn btn--secondary" onClick={onClose} disabled={sending}>
            Cancel
          </button>
          <button
            className="btn btn--primary"
            onClick={handleSubmit}
            disabled={sending || !description.trim()}
          >
            {sending ? "Creating..." : "Create"}
          </button>
        </div>
      </div>
    </div>
  );
}
