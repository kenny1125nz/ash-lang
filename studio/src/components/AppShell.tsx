import { useState, useEffect, useCallback, useRef } from "react";
import { store } from "../store/store";
import { StoreState, TreeNode } from "../types";
import { TabBar } from "./TabBar";
import { TreeContextMenu, MenuItem } from "./TreeContextMenu";
import { StatusBar } from "./StatusBar";
import { ProjectOpenOverlay } from "./ProjectOpenOverlay";
import { ConfirmationDialog } from "./ConfirmationDialog";
import { RightPanel, HistoryEntry, ProcessEntry } from "./RightPanel";
import { NewArtifactModal } from "./NewArtifactModal";
import { ProjectView } from "./ProjectView";
import { ASHD_ORIGIN } from "../config";
import { openTabSocket, flushInstructBuffer } from "../ws-client";
import { toDirName } from "../path-utils";

interface OpenResult {
  ok: boolean;
  error?: string;
  barePath?: boolean;
}

function countRunning(node: TreeNode | null): number {
  if (!node) return 0;
  if (node.status === "running") return 1;
  if (!node.children) return 0;
  return node.children.reduce((sum, c) => sum + countRunning(c), 0);
}

export function AppShell() {
  const [snapshot, setSnapshot] = useState<StoreState>(store.getState());
  const [showOverlay, setShowOverlay] = useState(false);
  const [confirmBarePath, setConfirmBarePath] = useState<string | null>(null);
  const [rightCollapsed, setRightCollapsed] = useState(true);
  const [rightWidth, setRightWidth] = useState(300);
  const [contentRefreshKey, setContentRefreshKey] = useState(0);
  const [processes, setProcesses] = useState<ProcessEntry[]>([]);
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [newArtifactType, setNewArtifactType] = useState<string | null>(null);
  const [newArtifactContainer, setNewArtifactContainer] = useState("");
  const cleanupsRef = useRef<Map<string, () => void>>(new Map());

  useEffect(() => {
    const unsub = store.subscribe(() => setSnapshot(store.getState()));
    return unsub;
  }, []);

  useEffect(() => {
    let cancelled = false;
    fetch(`${ASHD_ORIGIN}/projects`)
      .then((res) => res.ok ? res.json() : [])
      .then((projects: any[]) => {
        if (cancelled || !Array.isArray(projects)) return;
        for (const p of projects) {
          if (p.id && p.tree) {
            store.addTab(p.id, p.tree);
          }
        }
      })
      .catch(() => {});
    return () => { cancelled = true; };
  }, []);

  useEffect(() => {
    const tabs = snapshot.tabs;
    const cleanupMap = cleanupsRef.current;
    for (const tab of tabs) {
      if (tab.treeRoot && !cleanupMap.has(tab.id) && tab.projectPath) {
        let currentInstructId: string | null = null;
        const cleanup = openTabSocket(
          tab.id,
          tab.projectPath,
          () => setContentRefreshKey((k) => k + 1),
          (line) => {
            if (!currentInstructId) {
              currentInstructId = crypto.randomUUID?.() || `${Date.now()}-${Math.random().toString(36).slice(2)}`;
              setHistory((prev) => [{
                id: currentInstructId!,
                instruction: "",
                filePath: "",
                timestamp: new Date().toISOString(),
                outcome: "running",
                output: line,
              }, ...prev]);
            } else {
              setHistory((prev) => prev.map((e) =>
                e.id === currentInstructId
                  ? { ...e, output: e.output ? e.output + '\n' + line : line }
                  : e
              ));
            }
          },
          (result) => {
            const lines = flushInstructBuffer();
            const id = currentInstructId || crypto.randomUUID?.() || `${Date.now()}-${Math.random().toString(36).slice(2)}`;
            setHistory((prev) => {
              const existing = prev.find((e) => e.id === id);
              if (existing) {
                return prev.map((e) =>
                  e.id === id
                    ? { ...e, instruction: result.instruction || e.instruction, filePath: result.file_path || e.filePath, outcome: result.exit_code ? "failed" : "passed" as const, output: lines.join('\n') || e.output }
                    : e
                );
              }
              return [{
                id,
                instruction: result.instruction || "",
                filePath: result.file_path || "",
                timestamp: new Date().toISOString(),
                outcome: result.exit_code ? "failed" : "passed",
                output: lines.join('\n'),
              }, ...prev];
            });
            currentInstructId = null;
          },
        );
        cleanupMap.set(tab.id, cleanup);
      }
    }
    for (const [id, cleanup] of cleanupMap) {
      if (!tabs.find((t) => t.id === id)) {
        cleanup();
        cleanupMap.delete(id);
      }
    }
  }, [snapshot.tabs]);

  const handleSwitchTab = useCallback((id: string) => {
    store.switchTab(id);
  }, []);

  const handleCloseTab = useCallback((id: string) => {
    const cleanup = cleanupsRef.current.get(id);
    if (cleanup) {
      cleanup();
      cleanupsRef.current.delete(id);
    }
    store.removeTab(id);
  }, []);

  const handleNewProject = useCallback(() => {
    setShowOverlay(true);
  }, []);

  const handleOverlayClose = useCallback(() => {
    setShowOverlay(false);
  }, []);

  const handleOpenProject = useCallback(
    async (path: string): Promise<OpenResult> => {
      try {
        const res = await fetch(`${ASHD_ORIGIN}/projects`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ path }),
        });

        if (!res.ok) {
          const body = await res.json().catch(() => ({ error: res.statusText }));
          store.setAshdConnected(false);
          return { ok: false as const, error: body.error || "Request failed" };
        }

        store.setAshdConnected(true);
        const data = await res.json();

        if (data.bare_path) {
          return { ok: true, barePath: true };
        }

        store.addTab(data.id || path, data.tree);
        return { ok: true as const };
      } catch {
        store.setAshdConnected(false);
        return { ok: false as const, error: "Cannot connect to ashd. Is it running?" };
      }
    },
    []
  );

  const handleRightResizeMouseDown = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const startWidth = rightWidth;
    const onMouseMove = (ev: MouseEvent) => {
      const delta = startX - ev.clientX;
      const newWidth = Math.max(180, Math.min(600, startWidth + delta));
      setRightWidth(newWidth);
    };
    const onMouseUp = () => {
      document.removeEventListener("mousemove", onMouseMove);
      document.removeEventListener("mouseup", onMouseUp);
    };
    document.addEventListener("mousemove", onMouseMove);
    document.addEventListener("mouseup", onMouseUp);
  }, [rightWidth]);

  const activeTab = snapshot.tabs.find((t) => t.id === snapshot.activeTabId);
  const activeTabRef = useRef(activeTab);
  activeTabRef.current = activeTab;

  const [menuPos, setMenuPos] = useState<{ x: number; y: number; path: string; node: TreeNode } | null>(null);

  const handleTreeContextMenu = useCallback((path: string, node: TreeNode, x: number, y: number) => {
    setMenuPos({ x, y, path, node });
  }, []);

  const handleRunTask = useCallback(async (path: string, node: TreeNode) => {
    if (!activeTabRef.current) return;
    const tab = activeTabRef.current;
    const taskPath = `.ash/${path}`;
    try {
      await fetch(`${ASHD_ORIGIN}/projects/${encodeURIComponent(tab.projectPath)}/run`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ task_path: taskPath }),
      });
    } catch {
      // Silently handle failure; status bar shows error via WS patches
    }
  }, []);

  const handleMenuClose = useCallback(() => {
    setMenuPos(null);
  }, []);

  const handleRefresh = useCallback(async () => {
    const tab = activeTabRef.current;
    if (!tab) return;
    try {
      const res = await fetch(`${ASHD_ORIGIN}/projects/${encodeURIComponent(tab.projectPath)}/`);
      if (res.ok) {
        const tree = await res.json();
        store.setTreeRoot(tab.id, tree);
      }
    } catch {}
  }, []);

  let statusPath: string | null = null;
  let treeRoot: TreeNode | null = null;

  if (activeTab) {
    statusPath = activeTab.treeRoot?.name || activeTab.projectPath;
    treeRoot = activeTab.treeRoot;
  }

  const runningCount = treeRoot ? countRunning(treeRoot) : 0;

  const handleRunActor = useCallback(async (actorPath: string, taskPath?: string) => {
    if (!activeTabRef.current) return;
    const tab = activeTabRef.current;
    const payload: Record<string, unknown> = { actor: actorPath };
    if (taskPath) payload.task_path = taskPath;
    try {
      await fetch(`${ASHD_ORIGIN}/projects/${encodeURIComponent(tab.projectPath)}/run`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload),
      });
    } catch {}
  }, []);

  const handleRightToggle = useCallback(() => {
    setRightCollapsed((c) => !c);
  }, []);

  const handleInspect = useCallback((taskId: string) => {
    if (!activeTabRef.current?.treeRoot) return;
    const findNode = (node: TreeNode, prefix: string): string | null => {
      if (node.last_run?.task_id === taskId) return prefix;
      if (!node.children) return null;
      for (const child of node.children) {
        const childPrefix = prefix ? `${prefix}/${toDirName(child.name)}` : toDirName(child.name);
        const found = findNode(child, childPrefix);
        if (found !== null) return found;
      }
      return null;
    };
    const path = findNode(activeTabRef.current.treeRoot, "");
    if (path !== null && activeTabRef.current) {
      store.setActiveSelection(activeTabRef.current.id, path);
    }
  }, []);

  const handlePause = useCallback((taskId: string) => {
    console.warn("Pause not implemented", taskId);
  }, []);

  const handleResume = useCallback((taskId: string) => {
    console.warn("Resume not implemented", taskId);
  }, []);

  const handleTerminate = useCallback(async (taskId: string) => {
    const tab = activeTabRef.current;
    if (!tab) return;
    try {
      await fetch(`${ASHD_ORIGIN}/projects/${encodeURIComponent(tab.projectPath)}/run`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ cancel_task_id: taskId }),
      });
    } catch {}
  }, []);

  const handleNewArtifactSubmit = useCallback(async (description: string) => {
    const tab = activeTabRef.current;
    if (!tab || !newArtifactType) return;
    const container = artifactToContainer(newArtifactType);
    const existingFiles = getExistingFileList(tab.treeRoot, container);
    const nextPrefix = getNextPrefix(tab.treeRoot, container);
    const instruction = [
      `Create a new ${newArtifactType} artifact in the ${container}/ directory.`,
      "",
      `User description: ${description}`,
      "",
      existingFiles.length > 0
        ? `Existing files in ${container}/:\n${existingFiles.map((f) => `- ${f}`).join("\n")}`
        : `The ${container}/ directory is empty — use prefix ${nextPrefix}.`,
      "",
      `Name the new file ${nextPrefix}-<descriptive-name>.md.`,
    ].join("\n");

    try {
      const res = await fetch(
        `${ASHD_ORIGIN}/projects/${encodeURIComponent(tab.projectPath)}/instruct`,
        {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ instruction, path: container }),
        }
      );
      if (!res.ok) throw new Error(await res.text().catch(() => "Request failed"));
    } catch {
      throw new Error("Failed to dispatch instruction");
    }
  }, [newArtifactType]);

  const handleNewArtifactOpen = useCallback((type: string) => {
    const container = artifactToContainer(type);
    setNewArtifactType(type);
    setNewArtifactContainer(container);
  }, []);

  const handleNewArtifactClose = useCallback(() => {
    setNewArtifactType(null);
    setNewArtifactContainer("");
  }, []);

  let contextMenuItems: MenuItem[] = [];
  if (menuPos && treeRoot) {
    const isRoot = menuPos.path === "";
    const isContainer = !!menuPos.node.children;
    if (isRoot || (isContainer && menuPos.node.name.toLowerCase() !== "actors")) {
      contextMenuItems.push({
        label: "New",
        children: ARTIFACT_TYPES.map((type) => ({
          label: type,
          action: () => handleNewArtifactOpen(type),
        })),
      });
    }

    contextMenuItems.push({ label: "Refresh", action: handleRefresh });

    const actorItems = buildActorMenuItems(treeRoot, menuPos.node, menuPos.path, handleRunActor);
    if (actorItems.length > 0) {
      contextMenuItems.push({
        label: "Run Actor",
        children: actorItems,
      });
    }
  }

  return (
      <div
        className="app-shell"
        style={{
          "--right-resize": rightCollapsed ? "0px" : "4px",
          "--right-width": rightCollapsed ? "0px" : `${rightWidth}px`,
        } as React.CSSProperties}
      >
      {!snapshot.ashdConnected && activeTab && (
        <div className="ashd-unavailable-banner">
          ashd unavailable — retrying…
        </div>
      )}
      <TabBar
        tabs={snapshot.tabs}
        activeTabId={snapshot.activeTabId}
        onSwitchTab={handleSwitchTab}
        onCloseTab={handleCloseTab}
        onNewProject={handleNewProject}
        onToggleRightPanel={handleRightToggle}
      />
      {activeTab ? (
        <ProjectView
          activeTab={activeTab}
          onContextMenu={handleTreeContextMenu}
          onRunTask={handleRunTask}
          contentRefreshKey={contentRefreshKey}
        />
      ) : (
        <div className="project-view" />
      )}
      {!rightCollapsed && <div className="resize-handle resize-handle--right" onMouseDown={handleRightResizeMouseDown} />}
      <RightPanel
        history={history}
        processes={processes}
        collapsed={rightCollapsed}
        onToggleCollapse={handleRightToggle}
        onInspect={handleInspect}
        onPause={handlePause}
        onResume={handleResume}
        onTerminate={handleTerminate}
      />
      <StatusBar
        projectPath={statusPath}
        runningCount={runningCount}
        ashdConnected={snapshot.ashdConnected}
      />

      {menuPos && (
        <TreeContextMenu
          x={menuPos.x}
          y={menuPos.y}
          items={contextMenuItems}
          onClose={handleMenuClose}
        />
      )}

      {showOverlay && (
        <ProjectOpenOverlay
          onOpen={handleOpenProject}
          onClose={handleOverlayClose}
          onConfirmBarePath={(path) => {
            setConfirmBarePath(path);
            setShowOverlay(false);
          }}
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

      {newArtifactType && (
        <NewArtifactModal
          artifactType={newArtifactType}
          container={newArtifactContainer}
          onClose={handleNewArtifactClose}
          onSubmit={handleNewArtifactSubmit}
        />
      )}
    </div>
  );
}

function buildActorMenuItems(
  treeRoot: TreeNode,
  node: TreeNode,
  path: string,
  onRunActor: (actorPath: string, taskPath?: string) => void,
): MenuItem[] {
  if (node.name.toLowerCase() === "actors") return [];

  const firstSlash = path.indexOf("/");
  const containerName = firstSlash < 0 ? path : path.slice(0, firstSlash);

  const actorsNode = treeRoot.children?.find((c) => c.name.toLowerCase() === "actors");
  if (!actorsNode?.children) return [];

  const taskPath = node.children ? undefined : `.ash/${path}`;

  const containerActors = actorsNode.children.find(
    (c) => c.name.toLowerCase() === containerName?.toLowerCase(),
  );

  const commonActors = actorsNode.children.find((c) => c.name.toLowerCase() === "common");
  const rootActors = actorsNode.children.filter((c) => !c.children && c.name.endsWith(".md"));

  const items: MenuItem[] = [];

  function addActors(nodes: TreeNode[], baseActorPath: string) {
    for (const child of nodes) {
      if (child.children) {
        const name = child.name.replace(/\.md$/i, "");
        items.push({
          label: name,
          action: () => onRunActor(`${baseActorPath}/${name}`, taskPath),
        });
      } else if (child.name.endsWith(".md")) {
        const name = child.name.replace(/\.md$/i, "");
        items.push({
          label: name,
          action: () => onRunActor(`${baseActorPath}/${name}`, taskPath),
        });
      }
    }
  }

  if (containerActors?.children) {
    addActors(containerActors.children, `actors/${containerName}`);
  }
  if (commonActors?.children) {
    addActors(commonActors.children, "actors/common");
  }
  if (rootActors.length > 0) {
    addActors(rootActors, "actors");
  }

  return items;
}

const ARTIFACT_TYPES = ["Goal", "Design", "Plan", "Actor", "Observation"] as const;

function artifactToContainer(type: string): string {
  switch (type) {
    case "Plan": return "master-plan";
    case "Observation": return "observations";
    default: return type.toLowerCase();
  }
}

function getNextPrefix(root: TreeNode | null, containerDir: string): string {
  const container = root?.children?.find(
    (c) => c.name.toLowerCase() === containerDir.toLowerCase()
  );
  const children = container?.children ?? [];
  let maxPrefix = 0;
  for (const child of children) {
    const match = child.name.match(/^(\d+)/);
    if (match) {
      const num = parseInt(match[1], 10);
      if (num > maxPrefix) maxPrefix = num;
    }
  }
  return String(maxPrefix + 1).padStart(2, "0");
}

function getExistingFileList(root: TreeNode | null, containerDir: string): string[] {
  const container = root?.children?.find(
    (c) => c.name.toLowerCase() === containerDir.toLowerCase()
  );
  if (!container?.children) return [];
  return container.children.map((c) => c.name).sort((a, b) =>
    a.localeCompare(b, undefined, { numeric: true })
  );
}
