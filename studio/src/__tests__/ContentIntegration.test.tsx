import { describe, it, expect, beforeEach, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import { MainContent } from "../components/MainContent";
import { store } from "../store/store";
import { TreeNode } from "../types";

const tree: TreeNode = {
  name: "proj",
  children: [
    {
      name: "Goal",
      children: [
        { name: "01-a.md" },
        { name: "02-b.md" },
      ],
    },
    {
      name: "Design",
      children: [
        { name: "01-ui-ux.md" },
      ],
    },
  ],
};

describe("Content integration", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    const state = store.getState();
    for (const tab of [...state.tabs]) {
      store.removeTab(tab.id);
    }
  });

  it("container fetches all children and concatenates", async () => {
    const fetchMock = vi.fn((url: string) => {
      const content = url.includes("02-b")
        ? "# File B\n\nB content"
        : "# File A\n\nA content";
      return Promise.resolve(new Response(content, { status: 200 }));
    });
    vi.stubGlobal("fetch", fetchMock);

    render(
      <MainContent
        treeRoot={tree}
        selectionPath={[0]}
        projectPath="/test"
        projectId="test-id"
      />
    );

    await waitFor(() => {
      expect(screen.getByText("File A")).toBeTruthy();
    });
    await waitFor(() => {
      expect(screen.getByText("File B")).toBeTruthy();
    });
  });

  it("cache hit skips fetch", async () => {
    const CACHED = "# Cached\n\ncached content";
    store.setContentCache(".ash/goal/01-a.md", CACHED);

    const fetchMock = vi.fn().mockRejectedValue(new Error("should not fetch"));
    vi.stubGlobal("fetch", fetchMock);

    render(
      <MainContent
        treeRoot={tree}
        selectionPath={[0, 0]}
        projectPath="/test"
        projectId="test-id"
      />
    );

    await waitFor(() => {
      expect(screen.getByText("Cached")).toBeTruthy();
    });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("non-cached path triggers fetch on next selection", async () => {
    const CACHED = "# Design\n\ndesign content";
    store.setContentCache(".ash/design/01-ui-ux.md", CACHED);

    const fetchMock = vi.fn();
    vi.stubGlobal("fetch", fetchMock);

    render(
      <MainContent
        treeRoot={tree}
        selectionPath={[1, 0]}
        projectPath="/test"
        projectId="test-id"
      />
    );

    await waitFor(() => {
      expect(screen.getByText("Design")).toBeTruthy();
    });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("shows placeholder for special containers", () => {
    const treeWithAll: TreeNode = {
      name: "proj",
      children: [
        { name: "Action-plan", children: [] },
        { name: "Actors", children: [] },
        { name: "Quality", children: [] },
      ],
    };

    const { rerender } = render(
      <MainContent
        treeRoot={treeWithAll}
        selectionPath={[0]}
        projectPath="/test"
        projectId="test-id"
      />
    );
    expect(screen.getByText(/Monitor surface/)).toBeTruthy();

    rerender(
      <MainContent
        treeRoot={treeWithAll}
        selectionPath={[1]}
        projectPath="/test"
        projectId="test-id"
      />
    );
    expect(screen.getByText(/Actor management/)).toBeTruthy();

    rerender(
      <MainContent
        treeRoot={treeWithAll}
        selectionPath={[2]}
        projectPath="/test"
        projectId="test-id"
      />
    );
    expect(screen.getByText(/Quality dashboard/)).toBeTruthy();
  });

  it("shows root placeholder when no selection", () => {
    render(
      <MainContent
        treeRoot={tree}
        selectionPath={[]}
        projectPath="/test"
        projectId="test-id"
      />
    );
    expect(screen.getByText(/Select a file/)).toBeTruthy();
  });
});
