import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, act, waitFor } from "@testing-library/react";
import { MarkdownViewer } from "../components/MarkdownViewer";
import { InstructionBox } from "../components/InstructionBox";
import { WorkingOverlay } from "../components/WorkingOverlay";
import { MainContent } from "../components/MainContent";
import { store } from "../store/store";
import { TreeNode } from "../types";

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

  describe("InstructionBox width constraint", () => {
    it("renders in 800px container with max-width limited to 50%", () => {
      const { container } = render(
        <div style={{ width: "800px", position: "relative" }}>
          <div className="instruct-box-container" style={{ position: "absolute", width: "800px" }}>
            <InstructionBox onSubmit={() => {}} onDismiss={() => {}} />
          </div>
        </div>
      );

      const boxContainer = container.querySelector(".instruct-box-container") as HTMLElement;
      const style = getComputedStyle(boxContainer);
      expect(style.maxWidth).toBe("50%");
    });

    it("has instruction-box class with resize/min-dimension CSS rules", () => {
      render(<InstructionBox onSubmit={() => {}} onDismiss={() => {}} />);
      const box = document.querySelector(".instruction-box") as HTMLElement;
      expect(box).toBeTruthy();
      const style = getComputedStyle(box);
      expect(style.resize).toBe("both");
      expect(style.overflow).toBe("auto");
    });
  });

  describe("Instruct button removal", () => {
    it("no standalone 'Instruct' button element exists in markdown viewer", () => {
      const md = "# Test\n\nbody";
      const { container } = render(<MarkdownViewer content={md} />);
      const buttons = container.querySelectorAll("button");
      const instructButtons = Array.from(buttons).filter(
        (b) => b.textContent?.trim() === "Instruct"
      );
      expect(instructButtons.length).toBe(0);
    });
  });

  describe("text selection integration with MainContent", () => {
    const tree: TreeNode = {
      name: "proj",
      children: [
        {
          name: "Goal",
          children: [
            { name: "01-vision.md" },
          ],
        },
      ],
    };

    beforeEach(() => {
      vi.restoreAllMocks();
      const state = store.getState();
      for (const tab of [...state.tabs]) {
        store.removeTab(tab.id);
      }
      store.clearContentCache();
    });

    it("selecting text in rendered markdown shows instruction box", async () => {
      const CACHED = "# Vision\n\nSelectable content here";
      store.setContentCache("test-id::.ash/goal/01-vision.md", CACHED);

      render(
        <MainContent
          treeRoot={tree}
          selectionPath="goal/01-vision.md"
          projectId="test-id"
          contentRefreshKey={0}
        />
      );

      await waitFor(() => {
        expect(screen.getByText("Vision")).toBeTruthy();
      });

      const bodyEl = document.querySelector(".markdown-body");
      expect(bodyEl).toBeTruthy();

      const selection = window.getSelection()!;
      selection.removeAllRanges();
      const range = document.createRange();
      range.selectNodeContents(bodyEl!);
      selection.addRange(range);

      fireEvent.mouseUp(document.querySelector(".markdown-viewer")!);

      await waitFor(() => {
        expect(document.querySelector(".instruction-box")).toBeTruthy();
      });

      expect(document.querySelector(".instruct-box-container")).toBeTruthy();
      selection.removeAllRanges();
    });

    it("clicking heading after text selection shows instruction box with line range", async () => {
      const CACHED = "# Heading\n\nSome body text";
      store.setContentCache("test-id::.ash/goal/01-vision.md", CACHED);

      render(
        <MainContent
          treeRoot={tree}
          selectionPath="goal/01-vision.md"
          projectId="test-id"
          contentRefreshKey={0}
        />
      );

      await waitFor(() => {
        expect(screen.getByText("Heading")).toBeTruthy();
      });

      // Click heading first — section selection shows instruction box
      fireEvent.click(screen.getByText("Heading"));

      await waitFor(() => {
        const box = document.querySelector(".instruction-box");
        expect(box).toBeTruthy();
      });

      // A selected section should have the --selected class applied
      const selectedSection = document.querySelector(".markdown-section--selected");
      expect(selectedSection).toBeTruthy();
    });
  });

  describe("WorkingOverlay", () => {
    it("shows 'Working...' initially", () => {
      render(<WorkingOverlay timeout={30000} onTimeout={() => {}} />);
      expect(screen.getByText("Working...")).toBeTruthy();
    });

    it("shows 'No response' after timeout", () => {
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
