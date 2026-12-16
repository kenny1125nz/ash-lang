import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { ActorManagementPanel, AssignmentMap } from "../components/ActorManagementPanel";
import { ProjectTree } from "../components/ProjectTree";
import { TreeNode } from "../types";

function makeFixture(): TreeNode {
  return {
    name: "Actors",
    children: [
      {
        name: "brainstorming",
        children: [
          { name: "01-assess.md" },
          { name: "02-expand.md" },
        ],
      },
      {
        name: "planner",
        children: [
          {
            name: "master_planning",
            children: [
              { name: "01-validate.md" },
            ],
          },
        ],
      },
    ],
  };
}

describe("ActorManagementPanel", () => {
  let onSelect: ReturnType<typeof vi.fn>;
  let onBack: ReturnType<typeof vi.fn>;
  let onAssignChange: ReturnType<typeof vi.fn>;
  let fixture: TreeNode;

  beforeEach(() => {
    vi.restoreAllMocks();
    onSelect = vi.fn();
    onBack = vi.fn();
    onAssignChange = vi.fn();
    fixture = makeFixture();
  });

  it("renders a flat actor list from a multi-set tree fixture", () => {
    render(
      <ActorManagementPanel
        actorsNode={fixture}
        onSelectActor={onSelect}
        onBack={onBack}
        assignmentData={null}
        onAssignmentChange={onAssignChange}
        projectPath="test-proj"
      />
    );

    const rows = screen.getAllByRole("row");
    expect(rows).toHaveLength(4);

    expect(screen.getByText("assess")).toBeInTheDocument();
    expect(screen.getByText("expand")).toBeInTheDocument();
    expect(screen.getByText("validate")).toBeInTheDocument();

    expect(screen.getByText("planner/master_planning")).toBeInTheDocument();
  });

  it("assignment dropdown writes placeholder and renders tags", () => {
    const initialAssignments: AssignmentMap = {};

    const { rerender, container } = render(
      <ActorManagementPanel
        actorsNode={fixture}
        onSelectActor={onSelect}
        onBack={onBack}
        assignmentData={initialAssignments}
        onAssignmentChange={onAssignChange}
        projectPath="test-proj"
      />
    );

    const assignBtns = screen.getAllByText("Assign");
    fireEvent.click(assignBtns[0]);
    fireEvent.click(screen.getByText("Goal"));
    expect(onAssignChange).toHaveBeenCalledWith(
      expect.objectContaining({
        "actors/brainstorming/01-assess.md": ["Goal"],
      })
    );

    const updated: AssignmentMap = { "actors/brainstorming/01-assess.md": ["Goal"] };
    rerender(
      <ActorManagementPanel
        actorsNode={fixture}
        onSelectActor={onSelect}
        onBack={onBack}
        assignmentData={updated}
        onAssignmentChange={onAssignChange}
        projectPath="test-proj"
      />
    );

    // Close dropdown to resolve text ambiguity
    fireEvent.click(screen.getAllByText("Assign")[0]);

    // Tag should now be the only "Goal" element
    expect(screen.getByText("Goal")).toBeInTheDocument();

    // Re-open dropdown and uncheck
    fireEvent.click(screen.getAllByText("Assign")[0]);
    const goalLabels = container.querySelectorAll(".assign-option");
    for (const label of goalLabels) {
      if (label.textContent?.trim() === "Goal") {
        fireEvent.click(label);
        break;
      }
    }
    expect(onAssignChange).toHaveBeenCalledWith(
      expect.objectContaining({
        "actors/brainstorming/01-assess.md": [],
      })
    );
  });

  it("clicking an actor row navigates directly to markdown view", () => {
    render(
      <ActorManagementPanel
        actorsNode={fixture}
        onSelectActor={onSelect}
        onBack={onBack}
        assignmentData={null}
        onAssignmentChange={onAssignChange}
        projectPath="test-proj"
      />
    );

    fireEvent.click(screen.getByText("assess"));
    expect(onSelect).toHaveBeenCalledWith("brainstorming/01-assess.md");

    fireEvent.click(screen.getByText("validate"));
    expect(onSelect).toHaveBeenCalledWith("planner/master_planning/01-validate.md");

    expect(onSelect).toHaveBeenCalledTimes(2);
  });

  it("shows inline warning when assignment data is null", () => {
    render(
      <ActorManagementPanel
        actorsNode={fixture}
        onSelectActor={onSelect}
        onBack={onBack}
        assignmentData={null}
        onAssignmentChange={onAssignChange}
        projectPath="test-proj"
      />
    );

    expect(screen.getByText(/Assignments not loaded/)).toBeInTheDocument();
  });

  it("adds temp row via form and removes it", () => {
    render(
      <ActorManagementPanel
        actorsNode={fixture}
        onSelectActor={onSelect}
        onBack={onBack}
        assignmentData={null}
        onAssignmentChange={onAssignChange}
        projectPath="test-proj"
      />
    );

    fireEvent.click(screen.getByText("Add actor"));

    fireEvent.change(screen.getByPlaceholderText("Actor name"), { target: { value: "test-actor" } });
    fireEvent.click(screen.getByText("Create"));

    expect(screen.getByText("test-actor")).toBeInTheDocument();
    expect(screen.getByText("(unsaved)")).toBeInTheDocument();

    fireEvent.click(screen.getByText("✕"));
    expect(screen.queryByText("test-actor")).not.toBeInTheDocument();
  });
});

describe("Per-container override tree rendering", () => {
  it("renders Actors sub-node under parent container", () => {
    const tree: TreeNode = {
      name: "my-project",
      children: [
        {
          name: "Goal",
          children: [
            { name: "01-vision.md" },
            {
              name: "actors",
              children: [
                { name: "01-review.md" },
              ],
            },
          ],
        },
        {
          name: "Actors",
          children: [],
        },
      ],
    };

    render(
      <ProjectTree
        root={tree}
        activeSelection={null}
        expandedPaths={new Set([
          "",
          "goal",
          "goal/actors",
        ])}
        containerFilter={[]}
        onSelect={() => {}}
        onContextMenu={() => {}}
        onToggleExpand={() => {}}
        onRunTask={() => {}}
      />
    );

    expect(screen.getByText("Actors")).toBeInTheDocument();
    expect(screen.getByText("01-review.md")).toBeInTheDocument();
  });
});
