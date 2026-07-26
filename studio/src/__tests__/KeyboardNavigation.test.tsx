import { describe, it, expect } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { ProjectTree } from "../components/ProjectTree";
import { TreeNode } from "../types";

const containerWithChildren: TreeNode = {
  name: "root",
  children: [
    {
      name: "Alpha",
      children: [{ name: "01-file.md" }, { name: "02-file.md" }],
    },
  ],
};

function expandedRoot() {
  const s = new Set<string>();
  s.add(JSON.stringify([]));
  return s;
}

describe("Keyboard navigation", () => {
  it("ArrowDown moves selection from root to first child", () => {
    const selections: number[][] = [];
    render(
      <ProjectTree
        root={containerWithChildren}
        activeSelection={null}
        expandedPaths={expandedRoot()}
        onSelect={(sel) => selections.push(sel)}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );

    const container = screen.getByText("root").closest(".tree-container")!;
    fireEvent.keyDown(container, { key: "ArrowDown" });
    expect(selections.length).toBeGreaterThanOrEqual(1);
    expect(selections[0]).toEqual([0]);
  });

  it("Enter selects the currently highlighted node", () => {
    const selections: number[][] = [];
    render(
      <ProjectTree
        root={containerWithChildren}
        activeSelection={null}
        expandedPaths={expandedRoot()}
        onSelect={(sel) => selections.push(sel)}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );

    const container = screen.getByText("root").closest(".tree-container")!;
    // Navigate down to first child
    fireEvent.keyDown(container, { key: "ArrowDown" });
    const afterDown = selections.length;
    // Enter should select the highlighted node
    fireEvent.keyDown(container, { key: "Enter" });
    expect(selections.length).toBe(afterDown + 1);
  });

  it("ArrowRight expands a collapsed container", () => {
    const expanded = expandedRoot();
    const toggles: number[][] = [];

    render(
      <ProjectTree
        root={containerWithChildren}
        activeSelection={[0]}
        expandedPaths={expanded}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={(path) => toggles.push(path)}
      />
    );

    const container = screen.getByText("root").closest(".tree-container")!;
    fireEvent.keyDown(container, { key: "ArrowRight" });
    expect(toggles.length).toBeGreaterThanOrEqual(1);
    expect(toggles[0]).toEqual([0]);
  });

  it("ArrowLeft collapses an expanded container", () => {
    const expanded = new Set<string>([JSON.stringify([]), JSON.stringify([0])]);
    const toggles: number[][] = [];

    render(
      <ProjectTree
        root={containerWithChildren}
        activeSelection={[0]}
        expandedPaths={expanded}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={(path) => toggles.push(path)}
      />
    );

    const container = screen.getByText("root").closest(".tree-container")!;
    fireEvent.keyDown(container, { key: "ArrowLeft" });
    expect(toggles.length).toBeGreaterThanOrEqual(1);
    expect(toggles[0]).toEqual([0]);
  });

  it("ArrowUp moves selection up after going down", () => {
    const selections: number[][] = [];

    render(
      <ProjectTree
        root={containerWithChildren}
        activeSelection={null}
        expandedPaths={expandedRoot()}
        onSelect={(sel) => selections.push(sel)}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );

    const container = screen.getByText("root").closest(".tree-container")!;
    // Navigate down
    fireEvent.keyDown(container, { key: "ArrowDown" });
    const afterDown = selections.length;
    expect(afterDown).toBeGreaterThanOrEqual(1);

    // Navigate up
    fireEvent.keyDown(container, { key: "ArrowUp" });
    const afterUp = selections.length;
    expect(afterUp).toBe(afterDown + 1);
  });
});
