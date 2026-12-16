import { describe, it, expect, beforeEach } from "vitest";
import { store } from "../store/store";
import { MOCK_TREE } from "../mock";

describe("Tab isolation", () => {
  beforeEach(() => {
    // Close all tabs by removing them
    const state = store.getState();
    for (const tab of [...state.tabs]) {
      store.removeTab(tab.id);
    }
  });

  it("priming the store with two tabs shows both tabs", () => {
    const id1 = store.addTab("/path/one", MOCK_TREE);
    const id2 = store.addTab("/path/two", {
      name: "other",
      children: [{ name: "doc.md", children: [{ name: "sub.md" }] }],
    });

    const state = store.getState();
    expect(state.tabs.length).toBe(2);
    expect(store.activeTab!.id).toBe(id2);
  });

  it("switching tabs changes the active tab", () => {
    const id1 = store.addTab("/path/one", MOCK_TREE);
    const id2 = store.addTab("/path/two", {
      name: "other",
      children: [{ name: "doc.md" }],
    });

    store.switchTab(id1);
    expect(store.activeTab!.id).toBe(id1);

    store.switchTab(id2);
    expect(store.activeTab!.id).toBe(id2);
  });

  it("each tab preserves its own tree root after switching", () => {
    const tree1 = { name: "project-alpha", children: [{ name: "docs.md" }] };
    const tree2 = { name: "project-beta", children: [{ name: "readme.md" }] };

    const id1 = store.addTab("/path/alpha", tree1);
    const id2 = store.addTab("/path/beta", tree2);

    store.switchTab(id1);
    expect(store.activeTab!.treeRoot?.name).toBe("project-alpha");

    store.switchTab(id2);
    expect(store.activeTab!.treeRoot?.name).toBe("project-beta");

    // Switch back — state preserved
    store.switchTab(id1);
    expect(store.activeTab!.treeRoot?.name).toBe("project-alpha");
  });

  it("tabs keep independent selection and expansion state", () => {
    const id1 = store.addTab("/path/a", MOCK_TREE);
    const id2 = store.addTab("/path/b", MOCK_TREE);

    store.switchTab(id1);
    store.setActiveSelection(id1, "action-plan/round-2");
    store.setExpandedPaths(id1, new Set(["action-plan"]));

    store.switchTab(id2);
    store.setActiveSelection(id2, "design/01-ui-ux.md");
    store.setExpandedPaths(id2, new Set(["actors", "design"]));

    // Tab 1 state
    store.switchTab(id1);
    expect(store.activeTab!.activeSelection).toEqual("action-plan/round-2");
    expect(store.activeTab!.expandedPaths.has("action-plan")).toBe(true);
    expect(store.activeTab!.expandedPaths.has("actors")).toBe(false);

    // Tab 2 state
    store.switchTab(id2);
    expect(store.activeTab!.activeSelection).toEqual("design/01-ui-ux.md");
    expect(store.activeTab!.expandedPaths.has("action-plan")).toBe(false);
    expect(store.activeTab!.expandedPaths.has("actors")).toBe(true);
    expect(store.activeTab!.expandedPaths.has("design")).toBe(true);
  });

  it("closing a tab removes it from the store", () => {
    const id1 = store.addTab("/path/a", MOCK_TREE);
    const id2 = store.addTab("/path/b", MOCK_TREE);

    store.removeTab(id1);
    const state = store.getState();
    expect(state.tabs.length).toBe(1);
    expect(state.tabs[0].id).toBe(id2);
  });

  it("closing the active tab switches to another tab", () => {
    const id1 = store.addTab("/path/a", MOCK_TREE);
    const id2 = store.addTab("/path/b", MOCK_TREE);

    store.removeTab(id2);
    expect(store.activeTab!.id).toBe(id1);
  });

  it("closing the last tab results in empty store", () => {
    const id1 = store.addTab("/path/a", MOCK_TREE);
    store.removeTab(id1);

    const state = store.getState();
    expect(state.tabs.length).toBe(0);
    expect(state.activeTabId).toBe("");
  });
});
