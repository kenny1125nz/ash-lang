import { useRef, useEffect } from "react";

interface ConfirmationDialogProps {
  message: string;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmationDialog({ message, onConfirm, onCancel }: ConfirmationDialogProps) {
  const confirmRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    confirmRef.current?.focus();
  }, []);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") onCancel();
  };

  return (
    <div className="overlay-backdrop" onClick={onCancel}>
      <div className="overlay" onClick={(e) => e.stopPropagation()} onKeyDown={handleKeyDown}>
        <p className="overlay-message">{message}</p>
        <div className="overlay-actions">
          <button className="btn btn--secondary" onClick={onCancel}>
            Cancel
          </button>
          <button className="btn btn--primary" ref={confirmRef} onClick={onConfirm}>
            Scaffold
          </button>
        </div>
      </div>
    </div>
  );
}
