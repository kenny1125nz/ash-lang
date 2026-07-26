import { store } from "./store/store";
import { WS_ORIGIN, ASHD_ORIGIN } from "./config";

export function openTabSocket(tabId: string, projectId: string, onRefresh: () => void) {
  closeTabSocket(tabId);

  const url = `${WS_ORIGIN}/projects/${encodeURIComponent(projectId)}/ws`;

  let ws: WebSocket;
  let reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  let reconnectAttempts = 0;

  function connect() {
    ws = new WebSocket(url);

    ws.onopen = () => {
      reconnectAttempts = 0;
      store.setAshdConnected(true);
      store.setWsSocket(tabId, ws);
    };

    ws.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data);
        if (data.op === "update" && data.path) {
          store.setContentCache(data.path, data.value);

          const tab = store.getState().tabs.find((t) => t.id === tabId);
          if (tab && tab.id === store.getState().activeTabId) {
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

export function closeTabSocket(tabId: string) {
  const tab = store.getState().tabs.find((t) => t.id === tabId);
  if (tab?.wsSocket) {
    tab.wsSocket.onclose = null;
    tab.wsSocket.close();
    store.setWsSocket(tabId, null);
  }
}
