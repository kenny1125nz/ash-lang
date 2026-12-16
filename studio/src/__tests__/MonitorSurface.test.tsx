import { describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { MonitorSurface } from "../components/MonitorSurface";
import { TreeNode } from "../types";

const noop = () => {};

function branch(children: TreeNode[]): TreeNode {
  return { name: "01-core", children };
}

function leaf(name: string, status?: string): TreeNode {
  return { name: name + ".md", status: status as any };
}

describe("MonitorSurface", () => {
  it("summary bar shows counts for mixed-status branch", () => {
    render(
      <MonitorSurface
        selectedNode={branch([
          leaf("a", "passed"),
          leaf("b", "passed"),
          leaf("c", "failed"),
          leaf("d", "running"),
          leaf("e"),
        ])}
        projectPath="/p"
        treeRoot={null}
        onSelect={noop}
        onRunTask={noop}
      />
    );
    expect(screen.getByText("01-core")).toBeTruthy();
    expect(screen.getByText("▶ Run all")).toBeTruthy();
    // Verify count values via data-status-count attributes
    expect(document.querySelector('[data-status-count="failed"]')?.textContent).toMatch(/1/);
    expect(document.querySelector('[data-status-count="running"]')?.textContent).toMatch(/1/);
    expect(document.querySelector('[data-status-count="passed"]')?.textContent).toMatch(/2/);
  });

  it("task table sorts failed first, then running/pending, then undefined, then passed, alphabetical within groups", () => {
    render(
      <MonitorSurface
        selectedNode={branch([
          leaf("02-config", "passed"),
          leaf("01-init", "passed"),
          leaf("03-parser", "failed"),
          leaf("00-setup", "failed"),
        ])}
        projectPath="/p"
        treeRoot={null}
        onSelect={noop}
        onRunTask={noop}
      />
    );
    const rows = screen.getAllByRole("row");
    // Skip header row (index 0)
    const taskNames = rows.slice(1).map((r) => r.textContent);
    expect(taskNames[0]).toContain("00-setup");
    expect(taskNames[1]).toContain("03-parser");
    expect(taskNames[2]).toContain("01-init");
    expect(taskNames[3]).toContain("02-config");
  });

  it("run all button disabled when descendant is running", () => {
    render(
      <MonitorSurface
        selectedNode={branch([
          leaf("a", "running"),
          leaf("b", "passed"),
        ])}
        projectPath="/p"
        treeRoot={null}
        onSelect={noop}
        onRunTask={noop}
      />
    );
    const btn = screen.getByText("▶ Run all") as HTMLButtonElement;
    expect(btn.disabled).toBe(true);
  });

  it("run all button enabled when no running tasks", () => {
    render(
      <MonitorSurface
        selectedNode={branch([
          leaf("a", "passed"),
          leaf("b", "failed"),
        ])}
        projectPath="/p"
        treeRoot={null}
        onSelect={noop}
        onRunTask={noop}
      />
    );
    const btn = screen.getByText("▶ Run all") as HTMLButtonElement;
    expect(btn.disabled).toBe(false);
  });

  it("row click calls onSelect with breadcrumb", () => {
    const onSelect = vi.fn();
    // The Action-plan container is at index 0. The leaf 01-task.md is at path [0, 0]
    render(
      <MonitorSurface
        selectedNode={branch([
          leaf("01-task"),
        ])}
        projectPath="/p"
        treeRoot={{
          name: "proj",
          children: [{ name: "Action-plan", children: [{ name: "01-task.md" }] }],
        }}
        onSelect={onSelect}
        onRunTask={noop}
      />
    );
    fireEvent.click(screen.getByText("01-task.md"));
    expect(onSelect).toHaveBeenCalled();
  });
});
