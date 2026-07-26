import { useState, useRef, useEffect } from "react";

interface InstructionBoxProps {
  onSubmit: (instruction: string) => void;
  onDismiss: () => void;
}

export function InstructionBox({ onSubmit, onDismiss }: InstructionBoxProps) {
  const [text, setText] = useState("");
  const textareaRef = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    textareaRef.current?.focus();
  }, []);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      if (text.trim()) {
        onSubmit(text.trim());
      }
    } else if (e.key === "Escape") {
      onDismiss();
    }
  };

  return (
    <div className="instruction-box">
      <textarea
        ref={textareaRef}
        className="instruction-box-textarea"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={handleKeyDown}
        rows={3}
        placeholder="Type instruction..."
      />
      <div className="instruction-box-actions">
        <button
          className="btn btn--primary btn--small"
          onClick={() => text.trim() && onSubmit(text.trim())}
          disabled={!text.trim()}
        >
          Send
        </button>
      </div>
    </div>
  );
}
