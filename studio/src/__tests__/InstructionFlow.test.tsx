import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent, waitFor, act } from "@testing-library/react";
import { MarkdownViewer } from "../components/MarkdownViewer";
import { InstructionBox } from "../components/InstructionBox";
import { WorkingOverlay } from "../components/WorkingOverlay";

describe("Instruction flow", () => {
  it("selecting a section triggers onSectionSelect", () => {
    const md = "# Section\n\nbody";
    const onSelect = vi.fn();
    render(<MarkdownViewer content={md} onSectionSelect={onSelect} />);

    fireEvent.click(screen.getByText("Section"));
    expect(onSelect).toHaveBeenCalledTimes(1);
    expect(onSelect).toHaveBeenCalledWith(
      expect.objectContaining({ heading: "Section", startLine: 1 })
    );
  });

  it("deselecting (click outside) triggers onSectionSelect(null)", () => {
    const md = "# S\n\nb";
    const onSelect = vi.fn();
    const { container } = render(
      <MarkdownViewer content={md} onSectionSelect={onSelect} />
    );

    fireEvent.click(screen.getByText("S"));
    expect(onSelect).toHaveBeenLastCalledWith(
      expect.objectContaining({ heading: "S" })
    );

    fireEvent.click(container.querySelector(".markdown-viewer")!);
    expect(onSelect).toHaveBeenLastCalledWith(null);
  });

  it("section element has data-section-path attribute", () => {
    const md = "# A\n\na\n## B\n\nb";
    render(<MarkdownViewer content={md} />);

    const sections = document.querySelectorAll("[data-section-path]");
    expect(sections.length).toBeGreaterThanOrEqual(1);
    const first = sections[0];
    expect(first.getAttribute("data-section-path")).toBe("0");
  });

  it("pressing Escape deselects and triggers onSectionSelect(null)", () => {
    const md = "# H\n\nb";
    const onSelect = vi.fn();
    render(<MarkdownViewer content={md} onSectionSelect={onSelect} />);

    fireEvent.click(screen.getByText("H"));
    expect(onSelect).toHaveBeenLastCalledWith(
      expect.objectContaining({ heading: "H" })
    );

    fireEvent.keyDown(document, { key: "Escape" });
    expect(onSelect).toHaveBeenLastCalledWith(null);
  });

  describe("InstructionBox", () => {
    it("renders textarea and send button", () => {
      render(
        <InstructionBox onSubmit={() => {}} onDismiss={() => {}} />
      );
      expect(screen.getByPlaceholderText("Type instruction...")).toBeTruthy();
      expect(screen.getByText("Send")).toBeTruthy();
    });

    it("calls onSubmit with text on Enter", () => {
      const onSubmit = vi.fn();
      render(<InstructionBox onSubmit={onSubmit} onDismiss={() => {}} />);

      const textarea = screen.getByPlaceholderText("Type instruction...");
      fireEvent.change(textarea, { target: { value: "fix this" } });
      fireEvent.keyDown(textarea, { key: "Enter" });
      expect(onSubmit).toHaveBeenCalledWith("fix this");
    });

    it("calls onDismiss on Escape", () => {
      const onDismiss = vi.fn();
      render(<InstructionBox onSubmit={() => {}} onDismiss={onDismiss} />);

      const textarea = screen.getByPlaceholderText("Type instruction...");
      fireEvent.keyDown(textarea, { key: "Escape" });
      expect(onDismiss).toHaveBeenCalled();
    });

    it("Shift+Enter inserts newline without submitting", () => {
      const onSubmit = vi.fn();
      render(<InstructionBox onSubmit={onSubmit} onDismiss={() => {}} />);

      const textarea = screen.getByPlaceholderText("Type instruction...") as HTMLTextAreaElement;
      fireEvent.change(textarea, { target: { value: "line1" } });
      fireEvent.keyDown(textarea, { key: "Enter", shiftKey: true });
      expect(onSubmit).not.toHaveBeenCalled();
    });
  });

  describe("WorkingOverlay", () => {
    it("shows 'Working...' initially", () => {
      render(<WorkingOverlay timeout={30000} onTimeout={() => {}} />);
      expect(screen.getByText("Working...")).toBeTruthy();
    });

    it("shows 'No response' after timeout", async () => {
      vi.useFakeTimers();
      const onTimeout = vi.fn();
      render(<WorkingOverlay timeout={30000} onTimeout={onTimeout} />);

      act(() => { vi.advanceTimersByTime(30000); });

      expect(screen.getByText("No response from agent.")).toBeTruthy();
      expect(onTimeout).toHaveBeenCalled();
      vi.useRealTimers();
    });
  });
});
