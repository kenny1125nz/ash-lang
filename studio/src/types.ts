export interface TreeNode {
  name: string;
  children?: TreeNode[];
  status?: "pending" | "running" | "passed" | "failed";
  last_run?: LastRun;
  metadata?: {
    agent?: string;
    model?: string;
  };
}

export interface LastRun {
  task_id: string;
  started_at: string;
  finished_at?: string;
  exit_code?: number;
  stderr?: string;
}

export interface Tab {
  id: string;
  projectPath: string;
  treeRoot: TreeNode | null;
  activeSelection: number[] | null;
  expandedPaths: Set<string>;
  wsSocket: WebSocket | null;
}

export interface StoreState {
  tabs: Tab[];
  activeTabId: string;
  contentCache: Record<string, string>;
  ashdConnected: boolean;
}
