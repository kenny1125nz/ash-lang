import { useState, useEffect, useCallback, useRef } from "react";
import { store } from "../store/store";
import { StoreState, TreeNode } from "../types";
import { TabBar } from "./TabBar";
import { ProjectTree } from "./ProjectTree";
import { MainContent } from "./MainContent";
import { StatusBar } from "./StatusBar";
import { ProjectOpenOverlay } from "./ProjectOpenOverlay";
import { ConfirmationDialog } from "./ConfirmationDialog";

export function AppShell() {
  const [snapshot, setSnapshot] = useState<StoreState>(store.getState());
  const [showOverlay, setShowOverlay] = useState(false);
  const [confirmBarePath, setConfirmBarePath] = useState<string | null>(null);
  const treeRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const unsub = store.subscribe(() => setSnapshot(store.getState()));
    return unsub;
  }, []);

  const handleSwitchTab = useCallback((id: string) => {
    store.switchTab(id);
  }, []);

  const handleCloseTab = useCallback((id: string) => {
    store.removeTab(id);
  }, []);

  const handleNewProject = useCallback(() => {
    setShowOverlay(true);
  }, []);

  const handleOverlayClose = useCallback(() => {
    setShowOverlay(false);
  }, []);

  const handleOpenProject = useCallback(
    async (path: string) => {
      try {
        const res = await fetch("http://localhost:9878/projects", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ path }),
        });

        if (!res.ok) {
          const body = await res.json().catch(() => ({ error: res.statusText }));
          return { ok: false as const, error: body.error || "Request failed" };
        }

        const data = await res.json();

        store.addTab(data.id || path, data.tree);
        return { ok: true as const };
      } catch {
        return { ok: false as const, error: "Cannot connect to ashd. Is it running?" };
      }
    },
    []
  );

  const activeTab = snapshot.tabs.find((t) => t.id === snapshot.activeTabId);

  let treeEl: React.ReactNode = null;
  let statusPath: string | null = null;
  if (activeTab) {
    treeEl = (
      <ProjectTree
        root={activeTab.treeRoot}
        activeSelection={activeTab.activeSelection}
        expandedPaths={activeTab.expandedPaths}
        onSelect={(selection) => store.setActiveSelection(activeTab.id, selection)}
        onToggleExpand={(path) => {
          const key = JSON.stringify(path);
          const next = new Set(activeTab.expandedPaths);
          if (next.has(key)) {
            next.delete(key);
          } else {
            next.add(key);
          }
          store.setExpandedPaths(activeTab.id, next);
        }}
      />
    );
    statusPath = activeTab.projectPath;
  }

  return (
    <div className="app-shell">
      <TabBar
        tabs={snapshot.tabs}
        activeTabId={snapshot.activeTabId}
        onSwitchTab={handleSwitchTab}
        onCloseTab={handleCloseTab}
        onNewProject={handleNewProject}
      />
      <div className="tree-panel" ref={treeRef}>
        {treeEl}
      </div>
      <div className="resize-handle" />
      <MainContent />
      <StatusBar projectPath={statusPath} runningCount={0} />

      {showOverlay && (
        <ProjectOpenOverlay
          onOpen={handleOpenProject}
          onClose={handleOverlayClose}
          onConfirmBarePath={(path) => setConfirmBarePath(path)}
        />
      )}

      {confirmBarePath && (
        <ConfirmationDialog
          message={`The path "${confirmBarePath}" does not have a .ash/ directory. Scaffold it?`}
          onConfirm={async () => {
            await handleOpenProject(confirmBarePath);
            setConfirmBarePath(null);
          }}
          onCancel={() => setConfirmBarePath(null)}
        />
      )}
    </div>
  );
}
