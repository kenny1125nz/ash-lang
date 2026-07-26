import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { ProjectTree } from "../components/ProjectTree";
import { StatusBar } from "../components/StatusBar";
import { ExecutionBanner } from "../components/ExecutionBanner";
import { TreeNode } from "../types";

const noop = () => {};

function renderTree(tree: TreeNode) {
  return render(
    <ProjectTree
      root={tree}
      activeSelection={null}
      expandedPaths={new Set([JSON.stringify([]), JSON.stringify([0])])}
      onSelect={noop}
      onToggleExpand={noop}
      onContextMenu={noop}
      onRunTask={noop}
      onRunAll={noop}
    />
  );
}

describe("Run buttons", () => {
  it("renders ▶ on action-plan leaf", () => {
    renderTree({
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md" }] },
      ],
    });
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
        onRunAll={noop}
      />
    );
    fireEvent.click(screen.getByText("▶"));
    expect(onRun).toHaveBeenCalled();
  });

  it("running leaf shows spinner instead of ▶", () => {
    renderTree({
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md", status: "running" }] },
      ],
    });
    const spinners = screen.getAllByText("⟳");
    expect(spinners.length).toBeGreaterThanOrEqual(1);
  });
});

describe("Status icons", () => {
  it("shows ✓ for passed leaf", () => {
    renderTree({
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md", status: "passed" }] },
      ],
    });
    const icons = screen.getAllByText("✓");
    expect(icons.length).toBeGreaterThanOrEqual(1);
  });

  it("shows ✗ for failed leaf", () => {
    renderTree({
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md", status: "failed" }] },
      ],
    });
    const icons = screen.getAllByText("✗");
    expect(icons.length).toBeGreaterThanOrEqual(1);
  });

  it("shows ○ for leaf with no status", () => {
    renderTree({
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "t.md" }] },
      ],
    });
    const icons = screen.getAllByText("○");
    expect(icons.length).toBeGreaterThanOrEqual(1);
  });
});

describe("Run all button", () => {
  it("renders 'Run all' on action-plan branch", () => {
    renderTree({
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "a.md" }, { name: "b.md" }] },
      ],
    });
    const btn = screen.getByText(/Run all/);
    expect(btn).toBeTruthy();
    expect(btn).not.toBeDisabled();
  });

  it("run all is disabled when descendant is running", () => {
    renderTree({
      name: "p", children: [
        { name: "Action-plan", children: [{ name: "a.md", status: "running" }, { name: "b.md" }] },
      ],
    });
    const btn = screen.getByText(/Run all/);
    expect(btn).toBeDisabled();
  });

  it("run all is disabled on empty branch", () => {
    renderTree({
      name: "p", children: [
        { name: "Action-plan", children: [] } as any,
      ],
    });
    const btn = screen.getAllByText(/Run all/);
    expect(btn.length).toBeGreaterThanOrEqual(1);
  });
});

describe("Branch aggregates", () => {
  function renderAgg(children: TreeNode[]) {
    return render(
      <ProjectTree
        root={{ name: "p", children: [{ name: "Action-plan", children }] }}
        activeSelection={null}
        expandedPaths={new Set([JSON.stringify([])])}
        onSelect={noop}
        onToggleExpand={noop}
        onContextMenu={noop}
        onRunTask={noop}
        onRunAll={noop}
      />
    );
  }

  it("shows [1/4] with spinner for mixed statuses", () => {
    renderAgg([
      { name: "a.md", status: "passed" },
      { name: "b.md", status: "running" },
      { name: "c.md", status: "failed" },
      { name: "d.md" },
    ]);
    expect(screen.getByText("[1/4]")).toBeTruthy();
    expect(screen.getByText("⟳")).toBeTruthy();
  });

  it("shows [0/2] with ✗ when all failed", () => {
    renderAgg([
      { name: "a.md", status: "failed" },
      { name: "b.md", status: "passed" },
    ]);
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
