import { useState, useEffect, useCallback, useRef, useMemo } from "react";
import { store } from "../store/store";
import { StoreState, TreeNode } from "../types";
import { TabBar } from "./TabBar";
import { ProjectTree } from "./ProjectTree";
import { TreeContextMenu, MenuItem } from "./TreeContextMenu";
import { MainContent } from "./MainContent";
import { StatusBar } from "./StatusBar";
import { ProjectOpenOverlay } from "./ProjectOpenOverlay";
import { ConfirmationDialog } from "./ConfirmationDialog";
import { Sidebar, SidebarTab, getContainersForTab } from "./Sidebar";
import { RightPanel, HistoryEntry, ProcessEntry } from "./RightPanel";
import { NewArtifactModal } from "./NewArtifactModal";
import { ASHD_ORIGIN } from "../config";
import { openTabSocket, closeTabSocket } from "../ws-client";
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

function hasRunningDescendant(node: TreeNode | null): boolean {
  if (!node) return false;
  if (node.status === "running") return true;
  if (!node.children) return false;
  return node.children.some(hasRunningDescendant);
}

function containerHasRunning(root: TreeNode | null, containers: string[]): boolean {
  if (!root?.children) return false;
  return root.children.some(
    (c) => containers.some((cont) => c.name.toLowerCase() === cont.toLowerCase()) && hasRunningDescendant(c)
  );
}

export function AppShell() {
  const [snapshot, setSnapshot] = useState<StoreState>(store.getState());
  const [sidebarTab, setSidebarTab] = useState<SidebarTab | null>(null);
  const [showOverlay, setShowOverlay] = useState(false);
  const [confirmBarePath, setConfirmBarePath] = useState<string | null>(null);
  const [treeWidth, setTreeWidth] = useState(260);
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
        const cleanup = openTabSocket(
          tab.id,
          tab.projectPath,
          () => setContentRefreshKey((k) => k + 1)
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

  const handleResizeMouseDown = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const startWidth = treeWidth;
    const onMouseMove = (ev: MouseEvent) => {
      const delta = ev.clientX - startX;
      const newWidth = Math.max(120, Math.min(600, startWidth + delta));
      setTreeWidth(newWidth);
    };
    const onMouseUp = () => {
      document.removeEventListener("mousemove", onMouseMove);
      document.removeEventListener("mouseup", onMouseUp);
    };
    document.addEventListener("mousemove", onMouseMove);
    document.addEventListener("mouseup", onMouseUp);
  }, [treeWidth]);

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

  const [menuPos, setMenuPos] = useState<{ x: number; y: number; path: number[]; node: TreeNode } | null>(null);

  const handleTreeContextMenu = useCallback((path: number[], node: TreeNode, x: number, y: number) => {
    setMenuPos({ x, y, path, node });
  }, []);

  const handleRunTask = useCallback(async (path: number[], node: TreeNode) => {
    if (!activeTabRef.current) return;
    const tab = activeTabRef.current;
    const treeRoot = tab.treeRoot;
    if (!treeRoot) return;

    const parts: string[] = [];
    let current = treeRoot;
    for (let i = 0; i < path.length; i++) {
      current = current.children![path[i]];
      if (i < path.length - 1 || current.children) {
        parts.push(toDirName(current.name));
      }
    }
    parts.push(node.name);
    const taskPath = `.ash/${parts.join("/")}`;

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

  const handleCopyPath = useCallback(() => {
    if (!menuPos) return;
    const tab = activeTabRef.current;
    if (!tab?.treeRoot) return;
    const path = reconstructPath(tab.treeRoot, menuPos.path);
    navigator.clipboard.writeText(path).catch(() => {});
  }, [menuPos]);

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

  const handleOpenInFileManager = useCallback(() => {
    if (!menuPos) return;
    const tab = activeTabRef.current;
    if (!tab?.treeRoot) return;
    const path = reconstructPath(tab.treeRoot, menuPos.path);
    fetch(`${ASHD_ORIGIN}/projects/${encodeURIComponent(tab.projectPath)}/open`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ path }),
    }).catch(() => {});
  }, [menuPos]);

  let treeEl: React.ReactNode = null;
  let statusPath: string | null = null;
  let treeRoot: TreeNode | null = null;
  let selectionPath: number[] = [];
  let projectId = "";

  if (activeTab) {
    statusPath = activeTab.treeRoot?.name || activeTab.projectPath;
    projectId = activeTab.projectPath;
    treeRoot = activeTab.treeRoot;
    selectionPath = activeTab.activeSelection || [];

    const containerFilter = sidebarTab ? getContainersForTab(sidebarTab) : undefined;

    treeEl = (
      <ProjectTree
        root={activeTab.treeRoot}
        activeSelection={activeTab.activeSelection}
        expandedPaths={activeTab.expandedPaths}
        containerFilter={containerFilter}
        onSelect={(selection) => store.setActiveSelection(activeTab.id, selection)}
        onToggleExpand={(path) => {
          const key = JSON.stringify(path);
          const next = new Set(activeTab.expandedPaths);
          if (next.has(key)) next.delete(key);
          else next.add(key);
          store.setExpandedPaths(activeTab.id, next);
        }}
        onContextMenu={handleTreeContextMenu}
        onRunTask={handleRunTask}
      />
    );
  }

  const runningCount = treeRoot ? countRunning(treeRoot) : 0;

  const runningTabs = useMemo(() => {
    const tabs = new Set<SidebarTab>();
    if (!treeRoot) return tabs;
    for (const tab of ["planning", "execution", "actors"] as SidebarTab[]) {
      if (containerHasRunning(treeRoot, getContainersForTab(tab))) {
        tabs.add(tab);
      }
    }
    return tabs;
  }, [treeRoot]);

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
    const findNode = (node: TreeNode): number[] | null => {
      if (node.last_run?.task_id === taskId) return [];
      if (!node.children) return null;
      for (let i = 0; i < node.children.length; i++) {
        const found = findNode(node.children[i]);
        if (found !== null) return [i, ...found];
      }
      return null;
    };
    const path = findNode(activeTabRef.current.treeRoot);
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
    const isRoot = menuPos.path.length === 0;
    const isContainer = !!menuPos.node.children;
    contextMenuItems = [
      { label: "Copy path", action: handleCopyPath },
      { label: "Refresh", action: handleRefresh },
    ];
    if (!isRoot) {
      contextMenuItems.push({ label: "Open in file manager", action: handleOpenInFileManager });
    }

    // "New" sub-menu for container nodes and project root
    if (isRoot || (isContainer && menuPos.node.name.toLowerCase() !== "actors")) {
      contextMenuItems.push({
        label: "New ▸",
        children: ARTIFACT_TYPES.map((type) => ({
          label: type,
          action: () => handleNewArtifactOpen(type),
        })),
      });
    }

    // Build actor sub-menu from tree data
    const actorItems = buildActorMenuItems(treeRoot, menuPos.node, menuPos.path, handleRunActor);
    if (actorItems.length > 0) {
      contextMenuItems.push({
        label: "Run Actor ▸",
        children: actorItems,
      });
    }
  }

  return (
      <div
        className="app-shell"
        style={{
          "--tree-width": `${treeWidth}px`,
          "--sidebar-width": "48px",
          "--right-resize": rightCollapsed ? "0px" : "4px",
          "--right-width": rightCollapsed ? "0px" : `${rightWidth}px`,
        } as React.CSSProperties}
      >
      {!snapshot.ashdConnected && activeTab && (
        <div className="ashd-unavailable-banner">
          ashd unavailable — retrying…
        </div>
      )}
      <Sidebar
        activeTab={sidebarTab}
        onTabChange={setSidebarTab}
        runningTabs={runningTabs}
      />
      <TabBar
        tabs={snapshot.tabs}
        activeTabId={snapshot.activeTabId}
        onSwitchTab={handleSwitchTab}
        onCloseTab={handleCloseTab}
        onNewProject={handleNewProject}
        onToggleRightPanel={handleRightToggle}
      />
      <div className="tree-panel">
        {treeEl}
      </div>
      <div className="resize-handle" onMouseDown={handleResizeMouseDown} />
      <MainContent
        treeRoot={treeRoot}
        selectionPath={selectionPath}
        projectId={projectId}
        contentRefreshKey={contentRefreshKey}
      />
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

function reconstructPath(root: TreeNode, path: number[]): string {
  const parts: string[] = [];
  let node = root;
  for (let i = 0; i < path.length; i++) {
    node = node.children![path[i]];
    parts.push(toDirName(node.name));
  }
  return `.ash/${parts.join("/")}`;
}

function getParentName(root: TreeNode | null, path: number[]): string | null {
  if (!root || path.length < 2) return null;
  const parentPath = path.slice(0, -1);
  let node = root;
  for (const idx of parentPath) {
    if (!node.children) return null;
    node = node.children[idx];
  }
  return node.name;
}

function reconstructTaskPath(root: TreeNode, path: number[], node: TreeNode): string {
  const parts: string[] = [];
  let current = root;
  for (let i = 0; i < path.length; i++) {
    current = current.children![path[i]];
    if (i < path.length - 1 || current.children) {
      parts.push(toDirName(current.name));
    }
  }
  parts.push(node.name);
  return `.ash/${parts.join("/")}`;
}

function buildActorMenuItems(
  treeRoot: TreeNode,
  node: TreeNode,
  path: number[],
  onRunActor: (actorPath: string, taskPath?: string) => void,
): MenuItem[] {
  const isContainer = !!node.children;
  const parentName = getParentName(treeRoot, path);

  // Skip actor menu if right-clicked within the Actors tree itself
  if (parentName && parentName.toLowerCase() === "actors") return [];
  if (isContainer && node.name.toLowerCase() === "actors") return [];

  // For container nodes use their own name; for leaf nodes use the parent name
  let containerName: string | null;
  if (isContainer) {
    containerName = toDirName(node.name);
  } else {
    if (!parentName) return [];
    containerName = toDirName(parentName);
  }

  // Find the Actors node (handle either case)
  const actorsNode = treeRoot.children?.find((c) => c.name.toLowerCase() === "actors");
  if (!actorsNode?.children) return [];

  // Build task path if right-clicked on a file (leaf)
  const taskPath = isContainer ? undefined : reconstructTaskPath(treeRoot, path, node);

  // Find container-specific actor set
  const containerActors = actorsNode.children.find(
    (c) => c.name.toLowerCase() === containerName.toLowerCase(),
  );

  // Find universal actors (common/ and root-level files under actors/)
  const commonActors = actorsNode.children.find((c) => c.name.toLowerCase() === "common");
  const rootActors = actorsNode.children.filter((c) => !c.children && c.name.endsWith(".md"));

  const items: MenuItem[] = [];

  function addActors(nodes: TreeNode[], baseActorPath: string) {
    for (const child of nodes) {
      if (child.children) {
        // Multi-step actor (directory) — collapse to single item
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
