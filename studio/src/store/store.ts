import { Tab, TreeNode, StoreState } from "../types";

function sortTree(node: TreeNode): TreeNode {
  if (!node.children) return node;
  const sorted = node.children
    .map(sortTree)
    .sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }));
  return { ...node, children: sorted };
}

type Listener = () => void;

class Store {
  private state: StoreState;
  private listeners: Set<Listener> = new Set();

  constructor() {
    this.state = { tabs: [], activeTabId: "", contentCache: {}, ashdConnected: true };
  }

  getState(): StoreState {
    return this.state;
  }

  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  private emit() {
    for (const fn of this.listeners) fn();
  }

  addTab(projectPath: string, treeRoot: TreeNode): string {
    const existing = this.state.tabs.find((t) => t.id === projectPath);
    if (existing) {
      this.state = { ...this.state, activeTabId: projectPath };
      this.emit();
      return projectPath;
    }
    const sortedTree = sortTree(treeRoot);
    const tab: Tab = {
      id: projectPath,
      projectPath,
      treeRoot: sortedTree,
      activeSelection: null,
      expandedPaths: new Set<string>(),
      wsSocket: null,
    };
    this.state = {
      ...this.state,
      tabs: [...this.state.tabs, tab],
      activeTabId: projectPath,
    };
    this.emit();
    return projectPath;
  }

  removeTab(id: string) {
    const tabs = this.state.tabs.filter((t) => t.id !== id);
    let activeTabId = this.state.activeTabId;
    if (activeTabId === id) {
      activeTabId = tabs.length > 0 ? tabs[tabs.length - 1].id : "";
    }
    this.state = { ...this.state, tabs, activeTabId };
    this.emit();
  }

  switchTab(id: string) {
    if (this.state.tabs.find((t) => t.id === id)) {
      this.state = { ...this.state, activeTabId: id };
      this.emit();
    }
  }

  setActiveSelection(tabId: string, selection: string | null) {
    const tabs = this.state.tabs.map((t) =>
      t.id === tabId ? { ...t, activeSelection: selection } : t
    );
    this.state = { ...this.state, tabs };
    this.emit();
  }

  setExpandedPaths(tabId: string, expandedPaths: Set<string>) {
    const tabs = this.state.tabs.map((t) =>
      t.id === tabId ? { ...t, expandedPaths } : t
    );
    this.state = { ...this.state, tabs };
    this.emit();
  }

  setTreeRoot(tabId: string, root: TreeNode | null) {
    const sortedRoot = root ? sortTree(root) : null;
    const tabs = this.state.tabs.map((t) =>
      t.id === tabId ? { ...t, treeRoot: sortedRoot } : t
    );
    this.state = { ...this.state, tabs };
    this.emit();
  }

  setWsSocket(tabId: string, socket: WebSocket | null) {
    const tabs = this.state.tabs.map((t) =>
      t.id === tabId ? { ...t, wsSocket: socket } : t
    );
    this.state = { ...this.state, tabs };
    this.emit();
  }

  setContentCache(path: string, content: string) {
    this.state = {
      ...this.state,
      contentCache: { ...this.state.contentCache, [path]: content },
    };
    this.emit();
  }

  clearContentCache() {
    this.state = { ...this.state, contentCache: {} };
    this.emit();
  }

  setAshdConnected(connected: boolean) {
    this.state = { ...this.state, ashdConnected: connected };
    this.emit();
  }

  get activeTab(): Tab | undefined {
    return this.state.tabs.find((t) => t.id === this.state.activeTabId);
  }

  get contentCache(): Record<string, string> {
    return this.state.contentCache;
  }
}

export const store = new Store();
