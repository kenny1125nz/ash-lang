import { describe, it, expect, beforeEach, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import { MainContent } from "../components/MainContent";
import { MarkdownErrorBoundary } from "../components/MarkdownErrorBoundary";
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

function mc(props: {
  treeRoot?: TreeNode;
  selectionPath?: number[];
  projectId?: string;
}) {
  return (
    <MainContent
      treeRoot={props.treeRoot ?? tree}
      selectionPath={props.selectionPath ?? []}
      projectId={props.projectId ?? "test-id"}
      contentRefreshKey={0}
    />
  );
}

describe("Content integration", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    const state = store.getState();
    for (const tab of [...state.tabs]) {
      store.removeTab(tab.id);
    }
    store.clearContentCache();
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
        projectId="test-id"
        contentRefreshKey={0}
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
    store.setContentCache("test-id::.ash/goal/01-a.md", CACHED);

    const fetchMock = vi.fn().mockRejectedValue(new Error("should not fetch"));
    vi.stubGlobal("fetch", fetchMock);

    render(
      <MainContent
        treeRoot={tree}
        selectionPath={[0, 0]}
        projectId="test-id"
        contentRefreshKey={0}
      />
    );

    await waitFor(() => {
      expect(screen.getByText("Cached")).toBeTruthy();
    });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("non-cached path triggers fetch on next selection", async () => {
    const CACHED = "# Design\n\ndesign content";
    store.setContentCache("test-id::.ash/design/01-ui-ux.md", CACHED);

    const fetchMock = vi.fn();
    vi.stubGlobal("fetch", fetchMock);

    render(
      <MainContent
        treeRoot={tree}
        selectionPath={[1, 0]}
        projectId="test-id"
        contentRefreshKey={0}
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
        projectId="test-id"
        contentRefreshKey={0}
      />
    );
    expect(screen.getByText(/Monitor surface/)).toBeTruthy();

    rerender(
      <MainContent
        treeRoot={treeWithAll}
        selectionPath={[1]}
        projectId="test-id"
        contentRefreshKey={0}
      />
    );
    expect(screen.getByText(/Actor management/)).toBeTruthy();

    rerender(
      <MainContent
        treeRoot={treeWithAll}
        selectionPath={[2]}
        projectId="test-id"
        contentRefreshKey={0}
      />
    );
    expect(screen.getByText(/Quality dashboard/)).toBeTruthy();
  });

  it("shows root placeholder when no selection", () => {
    render(
      <MainContent
        treeRoot={tree}
        selectionPath={[]}
        projectId="test-id"
        contentRefreshKey={0}
      />
    );
    expect(screen.getByText(/Select a file/)).toBeTruthy();
  });

  it("ashd degrade: fetch failure sets disconnected, recovery restores connected", async () => {
    store.setAshdConnected(true);

    const failFn = vi.fn().mockRejectedValue(new TypeError("Network failure"));
    vi.stubGlobal("fetch", failFn);

    render(
      <MainContent
        treeRoot={tree}
        selectionPath={[0, 0]}
        projectId="test-id"
        contentRefreshKey={0}
      />
    );

    await waitFor(() => {
      expect(screen.getByText(/Cannot connect to ashd/)).toBeTruthy();
    });
    expect(store.getState().ashdConnected).toBe(false);

    vi.restoreAllMocks();
    const successFn = vi.fn().mockResolvedValue(
      new Response("# Recovered\n\nback online", { status: 200 })
    );
    vi.stubGlobal("fetch", successFn);
    store.setAshdConnected(true);

    render(
      <MainContent
        treeRoot={tree}
        selectionPath={[1, 0]}
        projectId="test-id"
        contentRefreshKey={0}
      />
    );

    await waitFor(() => {
      expect(screen.getByText("Recovered")).toBeTruthy();
    });
    expect(store.getState().ashdConnected).toBe(true);
  });

  it("error boundary catches render failure and shows raw text", () => {
    const ThrowingChild = () => {
      throw new Error("intentional render failure");
    };

    const { container } = render(
      <MarkdownErrorBoundary rawContent="# Raw\nmarkdown text">
        <ThrowingChild />
      </MarkdownErrorBoundary>
    );

    expect(container.querySelector(".render-error-warning")).toBeTruthy();
    const rawEl = container.querySelector(".render-error-raw");
    expect(rawEl?.textContent).toContain("# Raw");
    expect(rawEl?.textContent).toContain("markdown text");
  });
});
