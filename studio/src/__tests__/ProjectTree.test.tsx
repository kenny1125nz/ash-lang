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
  s.add("");
  return s;
}

function expandedAll() {
  const s = new Set<string>();
  s.add("");
  s.add("goal");
  s.add("design");
  return s;
}

describe("ProjectTree", () => {
  it("renders the root label", () => {
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={new Set()}
        containerFilter={[]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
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
        containerFilter={[]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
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
        containerFilter={[]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("01-vision.md")).toBeInTheDocument();
  });

  it("clicking a file node triggers onSelect", () => {
    const selections: string[] = [];
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expandedAll()}
        containerFilter={[]}
        onSelect={(sel) => selections.push(sel)}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onToggleExpand={() => {}}
      />
    );
  
    fireEvent.click(screen.getByText("01-vision.md"));
    expect(selections.length).toBe(1);
    expect(selections[0]).toEqual("goal/01-vision.md");
  });

  it("clicking a different node moves the selection", () => {
    const selections: string[] = [];
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expandedAll()}
        containerFilter={[]}
        onSelect={(sel) => selections.push(sel)}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onToggleExpand={() => {}}
      />
    );
  
    fireEvent.click(screen.getByText("01-vision.md"));
    fireEvent.click(screen.getByText("01-ui-ux.md"));
    expect(selections.length).toBe(2);
    expect(selections[1]).toEqual("design/01-ui-ux.md");
  });

  it("applies selected class to the active node", () => {
    render(
      <ProjectTree
        root={fixture}
        activeSelection="goal/01-vision.md"
        expandedPaths={expandedAll()}
        containerFilter={[]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onToggleExpand={() => {}}
      />
    );

    const label = screen.getByText("01-vision.md");
    const node = label.closest(".tree-node");
    expect(node).toHaveClass("tree-node--selected");
  });

  it("toggles chevron direction on expand/collapse", () => {
    const expanded = new Set<string>();
    expanded.add("");

    const { rerender } = render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expanded}
        containerFilter={[]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onToggleExpand={() => {}}
      />
    );

    const rootNode = screen.getByText("my-project");
    const chevron = rootNode.previousSibling;
    expect(chevron).toHaveClass("tree-chevron--expanded");

    rerender(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={new Set()}
        containerFilter={[]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onToggleExpand={() => {}}
      />
    );

    const rootNode2 = screen.getByText("my-project");
    const chevron2 = rootNode2.previousSibling;
    expect(chevron2).not.toHaveClass("tree-chevron--expanded");
  });

  it("right-click on leaf triggers onContextMenu", () => {
    const onCtx = vi.fn();
    render(
      <ProjectTree
        root={fixture}
        activeSelection={null}
        expandedPaths={expandedAll()}
        containerFilter={[]}
        onSelect={() => {}}
        onContextMenu={onCtx}
        onRunTask={() => {}}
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
        containerFilter={[]}
        onSelect={() => {}}
        onContextMenu={onCtx}
        onRunTask={() => {}}
        onToggleExpand={() => {}}
      />
    );

    fireEvent.contextMenu(screen.getByText("Goal"));
    expect(onCtx).toHaveBeenCalled();
  });
});
