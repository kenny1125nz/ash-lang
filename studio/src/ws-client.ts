import { store } from "./store/store";
import { WS_ORIGIN, ASHD_ORIGIN } from "./config";
import { TreeNode } from "./types";

export function openTabSocket(
  tabId: string,
  projectId: string,
  onRefresh: () => void,
) {
  closeTabSocket(tabId);

  const url = `${WS_ORIGIN}/projects/${encodeURIComponent(projectId)}/ws`;

  let ws: WebSocket;
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  let reconnectAttempts = 0;
  let isFirstOpen = true;

  function connect() {
    ws = new WebSocket(url);

    ws.onopen = () => {
      reconnectAttempts = 0;
      store.setWsSocket(tabId, ws);
      store.setAshdConnected(true);

      if (!isFirstOpen) {
        handleReconnect(tabId, projectId, onRefresh);
      }
      isFirstOpen = false;
    };

    ws.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data);
        if (data.op === "update" && data.path) {
          store.setContentCache(data.path, data.value);
          if (store.getState().activeTabId === tabId) {
            onRefresh();
          }
        } else if (data.op === "replace" && data.path && data.value) {
          applyReplacePatch(tabId, data.path, data.value);
          if (store.getState().activeTabId === tabId) {
            onRefresh();
          }
        }
      } catch {
        // ignore malformed messages
      }
    };

    ws.onclose = () => {
      store.setWsSocket(tabId, null);
      scheduleReconnect();
    };

    ws.onerror = () => {
      // onclose will fire after onerror
    };
  }

  function scheduleReconnect() {
    if (reconnectTimer) return;
    reconnectAttempts++;
    const delay = Math.min(1000 * Math.pow(2, reconnectAttempts - 1), 8000);
    reconnectTimer = setTimeout(() => {
      reconnectTimer = null;
      store.setAshdConnected(false);
      connect();
    }, delay);
  }

  function cleanup() {
    if (reconnectTimer) {
      clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
    if (ws) {
      ws.onclose = null;
      ws.close();
    }
  }

  connect();
  return cleanup;
}

export async function handleReconnect(
  tabId: string,
  projectId: string,
  onRefresh: () => void,
) {
  store.setAshdConnected(true);
  store.clearContentCache();

  try {
    const treeRes = await fetch(
      `${ASHD_ORIGIN}/projects/${encodeURIComponent(projectId)}/`
    );
    if (treeRes.ok) {
      const tree = await treeRes.json();
      store.setTreeRoot(tabId, tree);
    }
  } catch {
    // tree re-fetch failed; tree root stays as-is
  }

  onRefresh();
}

export function closeTabSocket(tabId: string) {
  const tab = store.getState().tabs.find((t) => t.id === tabId);
  if (tab?.wsSocket) {
    tab.wsSocket.onclose = null;
    tab.wsSocket.close();
    store.setWsSocket(tabId, null);
  }
}

// Apply a "replace" patch to the tree. Path is a JSON Pointer like
// "/action-plan/01-core/01-task/status". Strips trailing /status,
// walks tree children by name, sets node.status = value.
function applyReplacePatch(tabId: string, pointerPath: string, value: string) {
  const tab = store.getState().tabs.find((t) => t.id === tabId);
  if (!tab?.treeRoot) return;

  // Remove trailing /status and split
  const path = pointerPath.replace(/\/status$/, "");
  const segments = path.split("/").filter(Boolean);

  const root = tab.treeRoot;

  // Walk the tree by name segments
  function walk(nodes: TreeNode[], segs: string[]): TreeNode | null {
    if (segs.length === 0) return null;
    const name = segs[0];
    for (const child of nodes) {
      if (child.name === name) {
        if (segs.length === 1) {
          child.status = value as any;
          return child;
        }
        if (child.children) {
          return walk(child.children, segs.slice(1));
        }
        return null;
      }
    }
    return null;
  }

  if (walk([root], segments)) {
    store.setTreeRoot(tabId, root);
  }
}
