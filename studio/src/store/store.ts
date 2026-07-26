import { Tab, TreeNode, StoreState } from "../types";

type Listener = () => void;

function generateId(): string {
  return Math.random().toString(36).substring(2, 10);
}

class Store {
  private state: StoreState;
  private listeners: Set<Listener> = new Set();

  constructor() {
    this.state = { tabs: [], activeTabId: "" };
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
    const id = generateId();
    const tab: Tab = {
      id,
      projectPath,
      treeRoot,
      activeSelection: null,
      expandedPaths: new Set<string>(),
    };
    this.state = {
      ...this.state,
      tabs: [...this.state.tabs, tab],
      activeTabId: id,
    };
    this.emit();
    return id;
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

  setActiveSelection(tabId: string, selection: number[] | null) {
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
    const tabs = this.state.tabs.map((t) =>
      t.id === tabId ? { ...t, treeRoot: root } : t
    );
    this.state = { ...this.state, tabs };
    this.emit();
  }

  get activeTab(): Tab | undefined {
    return this.state.tabs.find((t) => t.id === this.state.activeTabId);
  }
}

export const store = new Store();
