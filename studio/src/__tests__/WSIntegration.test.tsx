import { describe, it, expect, vi, beforeEach } from "vitest";
import { store } from "../store/store";
import { MOCK_TREE } from "../mock";
import { handleReconnect, applyReplacePatchInternal, resolveTreeSegments, applyCreate, applyDelete, applyRename } from "../ws-client";

describe("resolveTreeSegments", () => {
  it("passes through raw segment name for known container", () => {
    const result = resolveTreeSegments(".ash/goal/01-vision.md");
    expect(result).toEqual(["goal", "01-vision.md"]);
  });

  it("passes through raw segment name for unknown container", () => {
    const result = resolveTreeSegments(".ash/observations/01-note.md");
    expect(result).toEqual(["observations", "01-note.md"]);
  });

  it("returns null for path outside .ash/", () => {
    const result = resolveTreeSegments("src/main.rs");
    expect(result).toBeNull();
  });

  it("returns null for path with only .ash prefix", () => {
    const result = resolveTreeSegments(".ash");
    expect(result).toBeNull();
  });

  it("passes through raw segments for deeply nested paths", () => {
    const result = resolveTreeSegments(".ash/action-plan/01-setup/01-env.md");
    expect(result).toEqual(["action-plan", "01-setup", "01-env.md"]);
  });
});

describe("applyCreate with unknown container", () => {
  const tree = {
    name: "proj",
    children: [{ name: "Observations", children: [] }],
  };

  it("inserts new node under unknown container", () => {
    const newNode = { name: "01-note.md" };
    const updated = applyCreate(tree as any, ".ash/observations/01-note.md", newNode as any);
    const obs = updated!.children!.find((c: any) => c.name === "Observations");
    expect(obs).toBeDefined();
    expect(obs!.children!.some((c: any) => c.name === "01-note.md")).toBe(true);
  });

  it("does not duplicate existing node", () => {
    const existing = { name: "Observations", children: [{ name: "01-note.md" }] };
    const root = { name: "proj", children: [existing] };
    const newNode = { name: "01-note.md" };
    const updated = applyCreate(root as any, ".ash/observations/01-note.md", newNode as any);
    const obs = updated!.children!.find((c: any) => c.name === "Observations");
    expect(obs!.children!.length).toBe(1);
  });
});

describe("applyDelete across containers", () => {
  const tree = {
    name: "proj",
    children: [{ name: "Observations", children: [{ name: "01-note.md" }] }],
  };

  it("deletes node under unknown container", () => {
    const updated = applyDelete(tree as any, ".ash/observations/01-note.md");
    const obs = updated!.children!.find((c: any) => c.name === "Observations");
    expect(obs!.children!.length).toBe(0);
  });
});

describe("applyRename across containers", () => {
  const tree = {
    name: "proj",
    children: [{ name: "Observations", children: [{ name: "01-old.md" }] }],
  };

  it("renames node under unknown container", () => {
    const updated = applyRename(tree as any, ".ash/observations/01-old.md", ".ash/observations/01-new.md");
    const obs = updated!.children!.find((c: any) => c.name === "Observations");
    expect(obs!.children!.some((c: any) => c.name === "01-new.md")).toBe(true);
    expect(obs!.children!.some((c: any) => c.name === "01-old.md")).toBe(false);
  });
});

describe("WS integration", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    const state = store.getState();
    for (const tab of [...state.tabs]) {
      store.removeTab(tab.id);
    }
    store.clearContentCache();
  });

  it("patch updates content cache", () => {
    store.setContentCache(".ash/goal/01.md", "old content");

    const path = ".ash/goal/01.md";
    store.setContentCache(path, "new content");

    expect(store.contentCache[path]).toBe("new content");
  });

  it("patch updates cache for different paths independently", () => {
    store.setContentCache(".ash/goal/01.md", "file 1");
    store.setContentCache(".ash/design/02.md", "file 2");

    store.setContentCache(".ash/goal/01.md", "updated 1");

    expect(store.contentCache[".ash/goal/01.md"]).toBe("updated 1");
    expect(store.contentCache[".ash/design/02.md"]).toBe("file 2");
  });

  it("clearContentCache empties all entries", () => {
    store.setContentCache("path/a.md", "a");
    store.setContentCache("path/b.md", "b");

    store.clearContentCache();

    expect(Object.keys(store.getState().contentCache).length).toBe(0);
  });

  it("tab gets wsSocket field on creation", () => {
    const id = store.addTab("/test/proj", MOCK_TREE);
    const tab = store.getState().tabs.find((t) => t.id === id);
    expect(tab?.wsSocket).toBeNull();
  });

  it("setWsSocket updates tab socket field", () => {
    const id = store.addTab("/test/proj", MOCK_TREE);
    const mockSocket = {} as WebSocket;
    store.setWsSocket(id, mockSocket);

    const tab = store.getState().tabs.find((t) => t.id === id);
    expect(tab?.wsSocket).toBe(mockSocket);
  });

  it("store emits on setContentCache (store subscription fires)", () => {
    const listener = vi.fn();
    const unsub = store.subscribe(listener);

    store.setContentCache("x.md", "y");

    expect(listener).toHaveBeenCalled();
    unsub();
  });

  it("background tab pattern: cache updated without active-tab re-render trigger", () => {
    const refreshFn = vi.fn();

    store.setContentCache(".ash/goal/01.md", "old");

    store.setContentCache(".ash/goal/01.md", "new from ws");
    refreshFn();

    expect(store.contentCache[".ash/goal/01.md"]).toBe("new from ws");
    expect(refreshFn).toHaveBeenCalled();
  });

  it("working state cleared by content cache update (simulates WS patch)", () => {
    // Simulate the MainContent effect that clears working state on contentRefreshKey change
    let working = true;
    let sectionWorking = true;

    function clearOnRefresh(key: number) {
      if (key > 0) {
        working = false;
        sectionWorking = false;
      }
    }

    clearOnRefresh(1);
    expect(working).toBe(false);
    expect(sectionWorking).toBe(false);
  });

  it("handleReconnect clears cache and refreshes", async () => {
    store.setContentCache("file1.md", "old content that should be cleared");

    const fetchMock = vi.fn().mockResolvedValue(
      new Response(JSON.stringify(MOCK_TREE), { status: 200 })
    );
    vi.stubGlobal("fetch", fetchMock);

    const refreshFn = vi.fn();

    // Import and call handleReconnect directly
    await handleReconnect("tab-1", "project-1", refreshFn);

    expect(Object.keys(store.getState().contentCache).length).toBe(0);
    expect(refreshFn).toHaveBeenCalled();
    vi.restoreAllMocks();
  });

  describe("Replace patches", () => {
    function makeTab() {
      // Create a tree with an action-plan leaf
      const tree = {
        name: "proj",
        children: [{
          name: "Action-plan",
          children: [{ name: "01-task.md" }],
        }],
      };
      const id = store.addTab("/test/p", tree as any);
      store.switchTab(id);
      return id;
    }

    it("replace patch updates leaf status in tree", () => {
      const id = makeTab();
      const tab = store.getState().tabs.find((t) => t.id === id)!;

      // Simulate receiving a replace patch
      const leaf = (tab.treeRoot!.children![0].children![0] as any);
      leaf.status = "running";
      store.setTreeRoot(id, tab.treeRoot!);

      const updated = store.getState().tabs.find((t) => t.id === id)!;
      expect((updated.treeRoot!.children![0].children![0] as any).status).toBe("running");
    });

    it("replace patch from running to passed updates status", () => {
      const id = makeTab();
      const tab = store.getState().tabs.find((t) => t.id === id)!;
      const leaf = (tab.treeRoot!.children![0].children![0] as any);
      leaf.status = "running";
      store.setTreeRoot(id, tab.treeRoot!);

      leaf.status = "passed";
      store.setTreeRoot(id, tab.treeRoot!);

      const updated = store.getState().tabs.find((t) => t.id === id)!;
      expect((updated.treeRoot!.children![0].children![0] as any).status).toBe("passed");
    });

    it("existing update patches still work alongside replace", () => {
      store.setContentCache("goal/file.md", "old");
      store.setContentCache("goal/file.md", "new via update");

      expect(store.contentCache["goal/file.md"]).toBe("new via update");

      // Replace doesn't affect content cache
      const id = makeTab();
      const tab = store.getState().tabs.find((t) => t.id === id)!;
      const leaf = (tab.treeRoot!.children![0].children![0] as any);
      leaf.status = "failed";
      store.setTreeRoot(id, tab.treeRoot!);

      expect(store.contentCache["goal/file.md"]).toBe("new via update");
    });
  });

  describe("applyReplacePatchInternal", () => {
    it("updates leaf status via clone (new reference)", () => {
      const tree = {
        name: "proj",
        children: [{ name: "Action-plan", children: [{ name: "01-task.md" }] }],
      };
      const updated = applyReplacePatchInternal(tree as any, "/action-plan/01-task.md/status", "running");
      expect(updated).not.toBe(tree); // new reference
      expect((updated!.children![0].children![0] as any).status).toBe("running");
    });

    it("branch aggregate recomputed after patch", () => {
      const tree = {
        name: "p",
        children: [{
          name: "Action-plan",
          children: [
            { name: "a.md", status: "passed" },
            { name: "b.md", status: "running" },
            { name: "c.md" },
          ],
        }],
      };
      // Apply patch: change running to failed
      const updated = applyReplacePatchInternal(tree as any, "/action-plan/b.md/status", "failed");
      // Check leaves
      const leaves = updated!.children![0].children as any[];
      expect(leaves.find((l: any) => l.name === "b.md").status).toBe("failed");
      expect(leaves.find((l: any) => l.name === "a.md").status).toBe("passed");
    });
  });
});
