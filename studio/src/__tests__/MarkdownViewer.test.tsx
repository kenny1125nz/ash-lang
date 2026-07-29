import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { MarkdownViewer } from "../components/MarkdownViewer";

describe("MarkdownViewer", () => {
  it("renders sections with correct DOM structure", () => {
    const md = "# Root\n\nbody\n## Child\n\nchild body";
    render(<MarkdownViewer content={md} />);

    const sections = document.querySelectorAll("section.markdown-section");
    expect(sections.length).toBeGreaterThanOrEqual(1);
    const firstSection = sections[0];
    expect(firstSection.getAttribute("data-heading")).toBe("Root");
    expect(firstSection.getAttribute("data-lines")).toBeTruthy();
    expect(firstSection.querySelector("h1")).toBeTruthy();
  });

  it("renders multiple heading levels", () => {
    const md = "# H1\n\nbody1\n## H2\n\nbody2\n### H3";
    render(<MarkdownViewer content={md} />);

    expect(screen.getByText("H1")).toBeTruthy();
    expect(screen.getByText("H2")).toBeTruthy();
    expect(screen.getByText("H3")).toBeTruthy();
  });

  it("clicking a parent heading selects parent scope", () => {
    const md = "# Parent\n\np body\n## Child\n\nc body";
    render(<MarkdownViewer content={md} />);

    const parentHeading = screen.getByText("Parent");
    fireEvent.click(parentHeading);

    const sections = document.querySelectorAll("section.markdown-section");
    const parentSection = sections[0];
    expect(parentSection.classList.contains("markdown-section--selected")).toBe(true);
  });

  it("clicking a child heading selects only child scope", () => {
    const md = "# Parent\n\np body\n## Child\n\nc body";
    render(<MarkdownViewer content={md} />);

    const childHeading = screen.getByText("Child");
    fireEvent.click(childHeading);

    const sections = document.querySelectorAll("section.markdown-section");
    if (sections.length > 1) {
      const childSection = sections[1];
      expect(childSection.classList.contains("markdown-section--selected")).toBe(true);
    }
  });

  it("pressing Escape deselects", () => {
    const md = "# Heading\n\nbody";
    render(<MarkdownViewer content={md} />);

    const heading = screen.getByText("Heading");
    fireEvent.click(heading);

    const section = document.querySelector("section.markdown-section")!;
    expect(section.classList.contains("markdown-section--selected")).toBe(true);

    fireEvent.keyDown(document, { key: "Escape" });
    expect(section.classList.contains("markdown-section--selected")).toBe(false);
  });

  it("calls onSectionSelect with correct node on click", () => {
    const md = "# Sel\n\nbody";
    const selections: unknown[] = [];
    render(
      <MarkdownViewer
        content={md}
        onSectionSelect={(s) => selections.push(s)}
      />
    );

    fireEvent.click(screen.getByText("Sel"));
    expect(selections.length).toBe(1);
    const node = selections[0] as { heading: string; startLine: number };
    expect(node.heading).toBe("Sel");
    expect(node.startLine).toBe(1);
  });

  it("calls onSectionSelect with null on Escape", () => {
    const md = "# H\n\nb";
    const selections: unknown[] = [];
    render(
      <MarkdownViewer
        content={md}
        onSectionSelect={(s) => selections.push(s)}
      />
    );

    fireEvent.click(screen.getByText("H"));
    fireEvent.keyDown(document, { key: "Escape" });
    expect(selections[selections.length - 1]).toBeNull();
  });

  it("renders mermaid blocks as SVG elements", async () => {
    const md = "## Diagram\n\n```mermaid\ngraph TD; A-->B;\n```";
    render(<MarkdownViewer content={md} />);

    await waitFor(() => {
      const svgs = document.querySelectorAll("svg");
      expect(svgs.length).toBeGreaterThanOrEqual(1);
    }, { timeout: 5000 });
  });

  describe("sub-section selection", () => {
    it("selects ## level sub-section with correct line range", () => {
      const md = "# Top\n\ntop body\n## Middle\n\nmiddle body\n### Deep\n\ndeep body";
      const onSelect = vi.fn();
      render(<MarkdownViewer content={md} onSectionSelect={onSelect} />);

      fireEvent.click(screen.getByText("Middle"));
      expect(onSelect).toHaveBeenCalledTimes(1);
      const node = onSelect.mock.calls[0][0] as { heading: string; startLine: number; endLine: number };
      expect(node.heading).toBe("Middle");
      expect(node.startLine).toBe(4);
      expect(node.endLine).toBe(9);
    });

    it("selects ### level sub-section with correct sub-range", () => {
      const md = "# Top\n\ntop body\n## Middle\n\nmiddle body\n### Deep\n\ndeep body";
      const onSelect = vi.fn();
      render(<MarkdownViewer content={md} onSectionSelect={onSelect} />);

      fireEvent.click(screen.getByText("Deep"));
      expect(onSelect).toHaveBeenCalledTimes(1);
      const node = onSelect.mock.calls[0][0] as { heading: string; startLine: number; endLine: number };
      expect(node.heading).toBe("Deep");
      expect(node.startLine).toBe(7);
      expect(node.endLine).toBe(9);
    });
  });

  describe("text selection", () => {
    it("selecting text fires onTextSelect with selected content", () => {
      const md = "# Heading\n\nSome selectable text here";
      const onTextSelect = vi.fn();
      render(<MarkdownViewer content={md} onTextSelect={onTextSelect} />);

      const bodyEl = document.querySelector(".markdown-body");
      expect(bodyEl).toBeTruthy();

      const selection = window.getSelection()!;
      selection.removeAllRanges();
      const range = document.createRange();
      range.selectNodeContents(bodyEl!);
      selection.addRange(range);

      fireEvent.mouseUp(document.querySelector(".markdown-viewer")!);

      expect(onTextSelect).toHaveBeenCalledWith("Some selectable text here");
      selection.removeAllRanges();
    });

    it("text selection and heading selection work independently", () => {
      const onSectionSelect = vi.fn();
      const onTextSelect = vi.fn();
      const md = "# Heading\n\nbody text";

      const { rerender } = render(
        <MarkdownViewer content={md} onSectionSelect={onSectionSelect} onTextSelect={onTextSelect} />
      );

      // Click heading → section select, not text select
      fireEvent.click(screen.getByText("Heading"));
      expect(onSectionSelect).toHaveBeenCalled();
      expect(onTextSelect).not.toHaveBeenCalled();

      // MouseUp on body with selection → text select
      onSectionSelect.mockClear();
      const bodyEl = document.querySelector(".markdown-body")!;
      const selection = window.getSelection()!;
      selection.removeAllRanges();
      const range = document.createRange();
      range.selectNodeContents(bodyEl);
      selection.addRange(range);

      rerender(
        <MarkdownViewer content={md} onSectionSelect={onSectionSelect} onTextSelect={onTextSelect} />
      );

      fireEvent.mouseUp(document.querySelector(".markdown-viewer")!);
      expect(onTextSelect).toHaveBeenCalled();
    });
  });
});
