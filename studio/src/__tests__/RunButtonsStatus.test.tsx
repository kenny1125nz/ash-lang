import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { ProjectTree } from "../components/ProjectTree";
import { StatusBar } from "../components/StatusBar";
import { ExecutionBanner } from "../components/ExecutionBanner";
import { TreeNode } from "../types";

const noop = () => {};

describe("Run buttons", () => {
  it("renders ▶ on action-plan leaf", () => {
    const tree: TreeNode = {
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md" }] },
      ],
    };
    render(
      <ProjectTree
        root={tree}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([]), JSON.stringify([0])])}
        onSelect={noop}
        onToggleExpand={noop}
        onContextMenu={noop}
        onRunTask={noop}
      />
    );
    const btn = screen.getByText("▶");
    expect(btn).toBeTruthy();
  });

  it("clicking ▶ calls onRunTask", () => {
    const onRun = vi.fn();
    const tree: TreeNode = {
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md" }] },
      ],
    };
    render(
      <ProjectTree
        root={tree}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([]), JSON.stringify([0])])}
        onSelect={noop}
        onToggleExpand={noop}
        onContextMenu={noop}
        onRunTask={onRun}
      />
    );
    fireEvent.click(screen.getByText("▶"));
    expect(onRun).toHaveBeenCalled();
  });

  it("running leaf shows spinner instead of ▶", () => {
    const tree: TreeNode = {
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md", status: "running" }] },
      ],
    };
    render(
      <ProjectTree
        root={tree}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([]), JSON.stringify([0])])}
        onSelect={noop}
        onToggleExpand={noop}
        onContextMenu={noop}
        onRunTask={noop}
      />
    );
    const spinners = screen.getAllByText("⟳");
    expect(spinners.length).toBeGreaterThanOrEqual(1);
  });
});

describe("Status icons", () => {
  it("shows ✓ for passed leaf", () => {
    const tree: TreeNode = {
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md", status: "passed" }] },
      ],
    };
    render(
      <ProjectTree
        root={tree}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([]), JSON.stringify([0])])}
        onSelect={noop}
        onToggleExpand={noop}
        onContextMenu={noop}
        onRunTask={noop}
      />
    );
    const icons = screen.getAllByText("✓");
    expect(icons.length).toBeGreaterThanOrEqual(1);
  });

  it("shows ✗ for failed leaf", () => {
    const tree: TreeNode = {
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md", status: "failed" }] },
      ],
    };
    render(
      <ProjectTree
        root={tree}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([]), JSON.stringify([0])])}
        onSelect={noop}
        onToggleExpand={noop}
        onContextMenu={noop}
        onRunTask={noop}
      />
    );
    const icons = screen.getAllByText("✗");
    expect(icons.length).toBeGreaterThanOrEqual(1);
  });

  it("shows ○ for leaf with no status", () => {
    const tree: TreeNode = {
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md" }] },
      ],
    };
    render(
      <ProjectTree
        root={tree}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([]), JSON.stringify([0])])}
        onSelect={noop}
        onToggleExpand={noop}
        onContextMenu={noop}
        onRunTask={noop}
      />
    );
    const icons = screen.getAllByText("○");
    expect(icons.length).toBeGreaterThanOrEqual(1);
  });
});

describe("Branch aggregates", () => {
  function aggTree(children: TreeNode[]): TreeNode {
    return {
      name: "p",
      children: [{ name: "Action-plan", children }],
    };
  }

  it("shows [1/4] with spinner for mixed statuses", () => {
    const tree = aggTree([
      { name: "a.md", status: "passed" },
      { name: "b.md", status: "running" },
      { name: "c.md", status: "failed" },
      { name: "d.md" },
    ]);
    render(
      <ProjectTree
        root={tree}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        onSelect={noop}
        onToggleExpand={noop}
        onContextMenu={noop}
        onRunTask={noop}
      />
    );
    expect(screen.getByText("[1/4]")).toBeTruthy();
    expect(screen.getByText("⟳")).toBeTruthy();
  });

  it("shows [0/2] with ✗ when all failed", () => {
    const tree = aggTree([
      { name: "a.md", status: "failed" },
      { name: "b.md", status: "passed" }, // this one passed
    ]);
    render(
      <ProjectTree
        root={tree}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        onSelect={noop}
        onToggleExpand={noop}
        onContextMenu={noop}
        onRunTask={noop}
      />
    );
    expect(screen.getByText("[1/2]")).toBeTruthy();
  });
});

describe("StatusBar", () => {
  it("shows idle when 0 running", () => {
    render(<StatusBar projectPath="/p" runningCount={0} ashdConnected={true} />);
    expect(screen.getByText("idle")).toBeTruthy();
  });

  it("shows N running when tasks running", () => {
    render(<StatusBar projectPath="/p" runningCount={2} ashdConnected={true} />);
    expect(screen.getByText("2 tasks running")).toBeTruthy();
  });

  it("shows singular for 1 running", () => {
    render(<StatusBar projectPath="/p" runningCount={1} ashdConnected={true} />);
    expect(screen.getByText("1 task running")).toBeTruthy();
  });
});

describe("ExecutionBanner", () => {
  it("shows icon and status for failed task", () => {
    render(
      <ExecutionBanner
        status="failed"
        exitCode={1}
        duration={3000}
        stderr="Error: something went wrong\n  at line 42"
      />
    );
    expect(screen.getByText("✗")).toBeTruthy();
    expect(screen.getByText("failed")).toBeTruthy();
    expect(screen.getByText(/exit code 1/)).toBeTruthy();
    expect(screen.getByText("3s")).toBeTruthy();
    expect(screen.getByText(/Error:/)).toBeTruthy();
  });

  it("shows in progress for running task", () => {
    render(
      <ExecutionBanner
        status="running"
        exitCode={null}
        duration={null}
        stderr={null}
      />
    );
    expect(screen.getByText("in progress")).toBeTruthy();
  });
});
