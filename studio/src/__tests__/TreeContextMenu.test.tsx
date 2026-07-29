import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, act } from "@testing-library/react";
import { store } from "../store/store";
import { AppShell } from "../components/AppShell";
import { MOCK_TREE } from "../mock";

function expandRoot(id: string) {
  const s = new Set<string>();
  s.add(JSON.stringify([]));
  store.setExpandedPaths(id, s);
}

function expandAll(id: string) {
  const s = new Set<string>();
  s.add(JSON.stringify([]));
  s.add(JSON.stringify([0]));
  s.add(JSON.stringify([1]));
  s.add(JSON.stringify([2]));
  s.add(JSON.stringify([3]));
  s.add(JSON.stringify([4]));
  s.add(JSON.stringify([5]));
  store.setExpandedPaths(id, s);
}

describe("Tree context menu integration", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    const state = store.getState();
    for (const tab of [...state.tabs]) {
      store.removeTab(tab.id);
    }
    store.clearContentCache();
    vi.stubGlobal("navigator", {
      clipboard: { writeText: vi.fn().mockResolvedValue(undefined) },
    });
  });

  it("copy path writes to clipboard", async () => {
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(
      new Response(JSON.stringify({}), { status: 200 })
    ));
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, [0, 0]);
    expandAll(id);
    render(<AppShell />);
    await act(async () => { await new Promise((r) => setTimeout(r, 0)); });

    fireEvent.contextMenu(screen.getByText("01-vision.md"));
    fireEvent.click(screen.getByText("Copy path"));
    expect(navigator.clipboard.writeText).toHaveBeenCalled();
  });

  it("refresh triggers fetch", async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      new Response(JSON.stringify(MOCK_TREE), { status: 200 })
    );
    vi.stubGlobal("fetch", fetchMock);
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, [0, 0]);
    expandAll(id);
    render(<AppShell />);
    await act(async () => { await new Promise((r) => setTimeout(r, 0)); });

    fireEvent.contextMenu(screen.getByText("01-vision.md"));
    fireEvent.click(screen.getByText("Refresh"));

    const refreshCalls = fetchMock.mock.calls.filter(
      (call: unknown[]) => typeof call[0] === "string" && (call[0] as string).includes("/projects/") && !(call[0] as string).includes("/open")
    );
    expect(refreshCalls.length).toBeGreaterThanOrEqual(1);
  });

  it("open in file manager calls POST", async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      new Response(JSON.stringify({}), { status: 200 })
    );
    vi.stubGlobal("fetch", fetchMock);
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    expandAll(id);
    render(<AppShell />);
    await act(async () => { await new Promise((r) => setTimeout(r, 0)); });

    fireEvent.contextMenu(screen.getByText("Goal"));
    fireEvent.click(screen.getByText("Open in file manager"));

    const postCalls = fetchMock.mock.calls.filter(
      (call: unknown[]) =>
        typeof call[0] === "string" &&
        (call[0] as string).includes("/open") &&
        (call[1] as any)?.method === "POST"
    );
    expect(postCalls.length).toBeGreaterThanOrEqual(1);
  });

  it("run item is disabled on action-plan leaf", () => {
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(
      new Response(JSON.stringify({}), { status: 200 })
    ));
    const tree = {
      name: "proj",
      children: [{ name: "Action-plan", children: [{ name: "01-task.md" }] }],
    };
    const id = store.addTab("/test/a", tree as any);
    store.switchTab(id);
    store.setActiveSelection(id, [0, 0]);
    const s = new Set<string>();
    s.add(JSON.stringify([]));
    s.add(JSON.stringify([0]));
    store.setExpandedPaths(id, s);
    render(<AppShell />);

    fireEvent.contextMenu(screen.getByText("01-task.md"));
    const runBtn = screen.getByText("Run");
    expect(runBtn).toBeTruthy();
    expect(runBtn).toBeDisabled();
  });
});
