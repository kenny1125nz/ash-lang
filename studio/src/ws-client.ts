import { store } from "./store/store";
import { WS_ORIGIN, ASHD_ORIGIN } from "./config";
import { TreeNode } from "./types";

let instructBuffer: string[] = [];

export function onInstructLine(line: string) {
  instructBuffer.push(line);
}

export function flushInstructBuffer(): string[] {
  const buf = instructBuffer;
  instructBuffer = [];
  return buf;
}

export function openTabSocket(
  tabId: string,
  projectId: string,
  onRefresh: () => void,
  onInstructLine?: (line: string) => void,
  onInstructComplete?: (result: { instruction?: string; file_path?: string; stderr?: string; exit_code?: number | null }) => void,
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
          const cacheKey = cachePath(projectId, data.path);
          store.setContentCache(cacheKey, data.value);
          if (store.getState().activeTabId === tabId) {
            onRefresh();
          }
        } else if (data.op === "replace" && data.path && data.value) {
          applyReplacePatch(tabId, data.path, data.value);
          if (store.getState().activeTabId === tabId) {
            onRefresh();
          }
        } else if (data.op === "tree") {
          handleTreeOp(tabId, data, onRefresh);
        } else if (data.op === "instruct_line") {
          instructBuffer.push(data.line);
          onInstructLine?.(data.line);
        } else if (data.op === "instruct_complete") {
          onInstructComplete?.({
            instruction: data.instruction,
            file_path: data.file_path,
            stderr: data.stderr,
            exit_code: data.exit_code,
          });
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

function cachePath(projectId: string, path: string): string {
  return `${projectId}::${path}`;
}

export function resolveTreeSegments(relPath: string): string[] | null {
  const parts = relPath.split("/").filter(Boolean);
  if (parts[0] !== ".ash" || parts.length < 2) return null;
  return [parts[1], ...parts.slice(2)];
}

function cloneNode(
  root: TreeNode,
  segments: string[],
  fn: (node: TreeNode) => TreeNode | null,
): TreeNode | null {
  if (segments.length === 0) return fn(root);
  if (!root.children) return root;
  return {
    ...root,
    children: root.children.flatMap((child) => {
      if (child.name.toLowerCase() !== segments[0].toLowerCase()) return [child];
      const updated = cloneNode(child, segments.slice(1), fn);
      return updated ? [updated] : [];
    }),
  };
}

export function applyDelete(root: TreeNode, relPath: string): TreeNode | null {
  const segs = resolveTreeSegments(relPath);
  if (!segs) return root;
  const targetName = segs[segs.length - 1];
  const parentSegs = segs.slice(0, -1);
  return cloneNode(root, parentSegs, (node) => {
    if (!node.children) return node;
    return {
      ...node,
      children: node.children.filter((c) => c.name !== targetName),
    };
  });
}

export function applyRename(root: TreeNode, oldRelPath: string, newRelPath: string): TreeNode | null {
  const segs = resolveTreeSegments(oldRelPath);
  if (!segs) return root;
  const newName = newRelPath.split("/").pop() || "";
  return cloneNode(root, segs, (node) => ({ ...node, name: newName }));
}

export function applyCreate(root: TreeNode, relPath: string, newNode: TreeNode): TreeNode | null {
  const segs = resolveTreeSegments(relPath);
  if (!segs) return root;
  const targetName = segs[segs.length - 1];
  const parentSegs = segs.slice(0, -1);
  return cloneNode(root, parentSegs, (node) => {
    const children = [...(node.children || [])];
    const exists = children.some((c) => c.name === targetName);
    if (exists) return node;
    children.push(newNode);
    children.sort((a, b) => a.name.localeCompare(b.name));
    return { ...node, children };
  });
}

function handleTreeOp(tabId: string, data: any, onRefresh: () => void) {
  const root = store.getState().tabs.find((t) => t.id === tabId)?.treeRoot ?? null;
  if (!root) return;

  let updated: TreeNode | null = null;
  if (data.action === "rename" && data.path && data.newPath) {
    updated = applyRename(root, data.path, data.newPath);
  } else if (data.action === "create" && data.path && data.node) {
    updated = applyCreate(root, data.path, data.node);
  } else if (data.action === "delete" && data.path) {
    updated = applyDelete(root, data.path);
  }

  if (updated) {
    store.setTreeRoot(tabId, updated);
    store.clearContentCache();
    onRefresh();
  }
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
  store.setTreeRoot(tabId, applyReplacePatchInternal(
    store.getState().tabs.find((t) => t.id === tabId)?.treeRoot ?? null,
    pointerPath,
    value,
  ));
}

export function applyReplacePatchInternal(
  root: TreeNode | null,
  pointerPath: string,
  value: string,
): TreeNode | null {
  if (!root) return null;

  const path = pointerPath.replace(/\/status$/, "");
  const segments = path.split("/").filter(Boolean);

  function cloneWithUpdate(node: TreeNode, segs: string[]): TreeNode {
    if (segs.length === 0) return { ...node, status: value as any };
    if (!node.children) return { ...node };
    return {
      ...node,
      children: node.children.map((child) =>
        child.name.toLowerCase() === segs[0].toLowerCase()
          ? cloneWithUpdate(child, segs.slice(1))
          : child
      ),
    };
  }

  return cloneWithUpdate(root, segments);
}
