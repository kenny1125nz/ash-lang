import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { Sidebar, getContainersForTab } from "../components/Sidebar";
import { ProjectTree } from "../components/ProjectTree";
import { TreeNode } from "../types";

const MOCK_TREE: TreeNode = {
  name: "my-project",
  children: [
    { name: "Goal", children: [{ name: "01-vision.md" }] },
    { name: "Design", children: [{ name: "01-ui-ux.md" }] },
    { name: "Master-plan", children: [{ name: "01-core.md" }] },
    { name: "Action-plan", children: [] },
    { name: "Actors", children: [] },
    { name: "Quality", children: [] },
  ],
};

describe("Sidebar", () => {
  it("renders three tab buttons", () => {
    render(
      <Sidebar activeTab={null} onTabChange={() => {}} runningTabs={new Set()} />
    );
    expect(screen.getByTitle("Planning")).toBeInTheDocument();
    expect(screen.getByTitle("Execution")).toBeInTheDocument();
    expect(screen.getByTitle("Actors")).toBeInTheDocument();
  });

  it("calls onTabChange with tab id when clicked", () => {
    const onChange = vi.fn();
    render(
      <Sidebar activeTab={null} onTabChange={onChange} runningTabs={new Set()} />
    );
    fireEvent.click(screen.getByTitle("Planning"));
    expect(onChange).toHaveBeenCalledWith("planning");
  });

  it("deselects tab when active tab is clicked again", () => {
    const onChange = vi.fn();
    render(
      <Sidebar activeTab="planning" onTabChange={onChange} runningTabs={new Set()} />
    );
    fireEvent.click(screen.getByTitle("Planning"));
    expect(onChange).toHaveBeenCalledWith(null);
  });

  it("calls onTabChange with null when collapse button clicked", () => {
    const onChange = vi.fn();
    render(
      <Sidebar activeTab="planning" onTabChange={onChange} runningTabs={new Set()} />
    );
    fireEvent.click(screen.getByTitle("Collapse sidebar"));
    expect(onChange).toHaveBeenCalledWith(null);
  });

  it("does not render collapse button when no tab is active", () => {
    const { container } = render(
      <Sidebar activeTab={null} onTabChange={() => {}} runningTabs={new Set()} />
    );
    expect(container.querySelector(".sidebar-collapse")).toBeNull();
  });

  it("marks active tab with sidebar-btn--active class", () => {
    const { container } = render(
      <Sidebar activeTab="actors" onTabChange={() => {}} runningTabs={new Set()} />
    );
    const btn = container.querySelector('[title="Actors"]');
    expect(btn?.className).toContain("sidebar-btn--active");
  });

  it("applies glow class to running tabs", () => {
    const { container } = render(
      <Sidebar activeTab={null} onTabChange={() => {}} runningTabs={new Set(["execution"])} />
    );
    const btn = container.querySelector('[title="Execution"]');
    expect(btn?.className).toContain("sidebar-btn--glow");
  });
});

describe("ProjectTree with containerFilter", () => {
  it("shows all containers when no filter is set", () => {
    render(
      <ProjectTree
        root={MOCK_TREE}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("Goal")).toBeInTheDocument();
    expect(screen.getByText("Design")).toBeInTheDocument();
    expect(screen.getByText("Action-plan")).toBeInTheDocument();
    expect(screen.getByText("Actors")).toBeInTheDocument();
    expect(screen.getByText("Quality")).toBeInTheDocument();
  });

  it("filters to planning containers only", () => {
    render(
      <ProjectTree
        root={MOCK_TREE}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        containerFilter={["goal", "design", "master-plan", "observations"]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("Goal")).toBeInTheDocument();
    expect(screen.getByText("Design")).toBeInTheDocument();
    expect(screen.getByText("Master-plan")).toBeInTheDocument();
    expect(screen.queryByText("Action-plan")).not.toBeInTheDocument();
    expect(screen.queryByText("Actors")).not.toBeInTheDocument();
    expect(screen.queryByText("Quality")).not.toBeInTheDocument();
  });

  it("filters to execution container only", () => {
    render(
      <ProjectTree
        root={MOCK_TREE}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        containerFilter={["Action-plan"]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("Action-plan")).toBeInTheDocument();
    expect(screen.queryByText("Goal")).not.toBeInTheDocument();
    expect(screen.queryByText("Actors")).not.toBeInTheDocument();
  });

  it("filters to actors container only", () => {
    render(
      <ProjectTree
        root={MOCK_TREE}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        containerFilter={["Actors"]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("Actors")).toBeInTheDocument();
    expect(screen.queryByText("Goal")).not.toBeInTheDocument();
    expect(screen.queryByText("Action-plan")).not.toBeInTheDocument();
  });

  it("is case insensitive when filtering", () => {
    render(
      <ProjectTree
        root={MOCK_TREE}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        containerFilter={["goal", "ACTION-PLAN"]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("Goal")).toBeInTheDocument();
    expect(screen.getByText("Action-plan")).toBeInTheDocument();
    expect(screen.queryByText("Design")).not.toBeInTheDocument();
  });

  it("unknown container appears in full tree but not under any tab", () => {
    const treeWithUnknown: TreeNode = {
      ...MOCK_TREE,
      children: [...(MOCK_TREE.children || []), { name: "new-stuff", children: [{ name: "doc.md" }] }],
    };
    const { unmount } = render(
      <ProjectTree
        root={treeWithUnknown}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("new-stuff")).toBeInTheDocument();
    unmount();

    const { unmount: unmount2 } = render(
      <ProjectTree
        root={treeWithUnknown}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        containerFilter={["goal", "design", "master-plan", "observations"]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.queryByText("new-stuff")).not.toBeInTheDocument();
    unmount2();
  });

  it("container becomes visible under tab when added to its config", () => {
    const tree: TreeNode = {
      name: "p",
      children: [
        { name: "goal", children: [{ name: "doc.md" }] },
        { name: "new-stuff", children: [{ name: "doc.md" }] },
      ],
    };
    render(
      <ProjectTree
        root={tree}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        containerFilter={["goal", "new-stuff"]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onRunTask={() => {}}
        onRunAll={() => {}}
        onToggleExpand={() => {}}
      />
    );
    expect(screen.getByText("goal")).toBeInTheDocument();
    expect(screen.getByText("new-stuff")).toBeInTheDocument();
  });

  it("getContainersForTab throws for unknown tab", () => {
    expect(() => {
      // @ts-expect-error testing runtime error
      getContainersForTab("bogus");
    }).toThrow("Unknown sidebar tab");
  });
});
