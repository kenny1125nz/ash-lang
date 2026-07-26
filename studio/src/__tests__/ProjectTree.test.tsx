import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { ProjectTree } from "../components/ProjectTree";
import { TreeNode } from "../types";

const fixture: TreeNode = {
  name: "my-project",
  children: [
    {
      name: "Goal",
      children: [{ name: "01-vision.md" }],
    },
    {
      name: "Design",
      children: [
        { name: "01-ui-ux.md" },
        { name: "02-tech-decisions.md" },
      ],
    },
  ],
};

function expandedRoot() {
  const s = new Set<string>();
  s.add(JSON.stringify([]));
  return s;
}

function expandedAll() {
  const s = new Set<string>();
  s.add(JSON.stringify([]));
  s.add(JSON.stringify([0]));
  s.add(JSON.stringify([1]));
  return s;
}

describe("ProjectTree", () => {
  it("renders the root label", () => {
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={new Set()}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("my-project")).toBeInTheDocument();
  });

  it("shows container names when root is expanded", () => {
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expandedRoot()}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("Goal")).toBeInTheDocument();
    expect(screen.getByText("Design")).toBeInTheDocument();
  });

  it("expanding a container shows its file children", () => {
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expandedAll()}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("01-vision.md")).toBeInTheDocument();
  });

  it("clicking a file node triggers onSelect", () => {
    const selections: number[][] = [];
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expandedAll()}
        onSelect={(sel) => selections.push(sel)}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
  
    fireEvent.click(screen.getByText("01-vision.md"));
    expect(selections.length).toBe(1);
    expect(selections[0]).toEqual([0, 0]);
  });

  it("clicking a different node moves the selection", () => {
    const selections: number[][] = [];
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expandedAll()}
        onSelect={(sel) => selections.push(sel)}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
  
    fireEvent.click(screen.getByText("01-vision.md"));
    fireEvent.click(screen.getByText("01-ui-ux.md"));
    expect(selections.length).toBe(2);
    expect(selections[1]).toEqual([1, 0]);
  });

  it("applies selected class to the active node", () => {
    render(
      <ProjectTree
        root={fixture}
        activeSelection={[0, 0]}
        expandedPaths={expandedAll()}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );

    const label = screen.getByText("01-vision.md");
    const node = label.closest(".tree-node");
    expect(node).toHaveClass("tree-node--selected");
  });

  it("toggles chevron direction on expand/collapse", () => {
    const expanded = new Set<string>();
    expanded.add(JSON.stringify([]));

    const { rerender } = render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expanded}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );

    const rootNode = screen.getByText("my-project");
    const chevron = rootNode.previousSibling;
    expect(chevron?.textContent).toBe("▼");

    rerender(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={new Set()}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );

    const rootNode2 = screen.getByText("my-project");
    const chevron2 = rootNode2.previousSibling;
    expect(chevron2?.textContent).toBe("▶");
  });

  it("right-click on leaf triggers onContextMenu", () => {
    const onCtx = vi.fn();
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expandedAll()}
        onSelect={() => {}}
        onContextMenu={onCtx}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );

    fireEvent.contextMenu(screen.getByText("01-vision.md"));
    expect(onCtx).toHaveBeenCalled();
  });

  it("right-click on container triggers onContextMenu", () => {
    const onCtx = vi.fn();
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expandedAll()}
        onSelect={() => {}}
        onContextMenu={onCtx}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );

    fireEvent.contextMenu(screen.getByText("Goal"));
    expect(onCtx).toHaveBeenCalled();
  });
});
