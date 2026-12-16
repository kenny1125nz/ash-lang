import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, act } from "@testing-library/react";
import { store } from "../store/store";
import { AppShell } from "../components/AppShell";
import { MOCK_TREE } from "../mock";

function expandRoot(id: string) {
  const s = new Set<string>();
  s.add("");
  store.setExpandedPaths(id, s);
}

function expandAll(id: string) {
  const s = new Set<string>();
  s.add("");
  s.add("action-plan");
  s.add("actors");
  s.add("design");
  s.add("goal");
  s.add("master-plan");
  s.add("quality");
  s.add("action-plan/round-1");
  s.add("action-plan/round-2");
  s.add("actors/action-plan");
  s.add("actors/common");
  s.add("actors/goal");
  s.add("actors/master-plan");
  s.add("goal/01-vision.md");
  s.add("design/01-ui-ux.md");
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
  });

  it("refresh triggers fetch", async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      new Response(JSON.stringify(MOCK_TREE), { status: 200 })
    );
    vi.stubGlobal("fetch", fetchMock);
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "goal/01-vision.md");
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

  it("actor sub-menu appears when right-clicking a container node", () => {
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(
      new Response(JSON.stringify({}), { status: 200 })
    ));
    const id = store.addTab("/test/a", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "design/01-ui-ux.md");
    expandAll(id);
    render(<AppShell />);
    act(() => { new Promise((r) => setTimeout(r, 0)); });

    // Switch to Execution tab to make Action-plan visible
    fireEvent.click(screen.getByTitle("Execution"));

    // Right-click the action-plan container node
    fireEvent.contextMenu(screen.getByText("Action-plan"));
    const runActor = screen.getByText("Run Actor");
    expect(runActor).toBeTruthy();
  });

  it("actor menu items reflect container-specific actors", () => {
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(
      new Response(JSON.stringify({}), { status: 200 })
    ));
    const id = store.addTab("/test/b", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "design/01-ui-ux.md");
    expandAll(id);
    render(<AppShell />);
    act(() => { new Promise((r) => setTimeout(r, 0)); });

    // Switch to Execution tab to make Action-plan visible
    fireEvent.click(screen.getByTitle("Execution"));

    // Right-click action-plan → actors from actors/action-plan/ should appear
    fireEvent.contextMenu(screen.getByText("Action-plan"));
    fireEvent.mouseEnter(screen.getByText("Run Actor"));
    expect(screen.getByText("implement")).toBeTruthy();
    expect(screen.getByText("oneshot-implement")).toBeTruthy();
    expect(screen.getByText("refine")).toBeTruthy();
    // validate is a multi-step actor (directory) — collapsed to single item
    expect(screen.getByText("validate")).toBeTruthy();
  });

  it("multi-step actor appears as single collapsed item", () => {
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(
      new Response(JSON.stringify({}), { status: 200 })
    ));
    const id = store.addTab("/test/d", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "design/01-ui-ux.md");
    expandAll(id);
    render(<AppShell />);
    act(() => { new Promise((r) => setTimeout(r, 0)); });

    // Switch to Execution tab to make Action-plan visible
    fireEvent.click(screen.getByTitle("Execution"));

    fireEvent.contextMenu(screen.getByText("Action-plan"));
    fireEvent.mouseEnter(screen.getByText("Run Actor"));
    // "validate" is a directory with sub-steps — should appear as single item
    expect(screen.getByText("validate")).toBeTruthy();
    // Sub-step filenames should NOT appear as menu items
    expect(screen.queryByText("01-check")).toBeFalsy();
    expect(screen.queryByText("02-report")).toBeFalsy();
  });

  it("common actors appear on right-click of any container", () => {
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(
      new Response(JSON.stringify({}), { status: 200 })
    ));
    const id = store.addTab("/test/c", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "goal/01-vision.md");
    expandAll(id);
    render(<AppShell />);
    act(() => { new Promise((r) => setTimeout(r, 0)); });

    // Right-click master-plan → verify actors from actors/master-plan/ plus common/
    fireEvent.contextMenu(screen.getByText("Master-plan"));
    fireEvent.mouseEnter(screen.getByText("Run Actor"));
    expect(screen.getByText("scaffold")).toBeTruthy();
    expect(screen.getByText("archive")).toBeTruthy();
  });
});
