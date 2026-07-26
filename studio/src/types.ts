export interface TreeNode {
  name: string;
  children?: TreeNode[];
}

export interface Tab {
  id: string;
  projectPath: string;
  treeRoot: TreeNode | null;
  activeSelection: number[] | null;
  expandedPaths: Set<string>;
}

export interface StoreState {
  tabs: Tab[];
  activeTabId: string;
  contentCache: Record<string, string>;
  ashdConnected: boolean;
}
