import { useState, useMemo } from "react";
import { TreeNode, Tab } from "../types";
import { Sidebar, SidebarTab, getContainersForTab, SIDEBAR_TABS } from "./Sidebar";
import { TreeContentPanel } from "./TreeContentPanel";

interface ProjectViewProps {
  activeTab: Tab;
  onContextMenu: (path: string, node: TreeNode, x: number, y: number) => void;
  onRunTask: (path: string, node: TreeNode) => void;
  contentRefreshKey: number;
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

export function ProjectView({
  activeTab,
  onContextMenu,
  onRunTask,
  contentRefreshKey,
}: ProjectViewProps) {
  const [sidebarTab, setSidebarTab] = useState<SidebarTab>("planning");

  const treeRoot = activeTab.treeRoot;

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

  const containerFilter = getContainersForTab(sidebarTab);
  const rootLabel = SIDEBAR_TABS.find((t) => t.id === sidebarTab)?.label ?? "Project";

  return (
    <div className="project-view">
      <Sidebar
        activeTab={sidebarTab}
        onTabChange={setSidebarTab}
        runningTabs={runningTabs}
      />
      <TreeContentPanel
        activeTab={activeTab}
        containerFilter={containerFilter}
        rootLabel={rootLabel}
        onContextMenu={onContextMenu}
        onRunTask={onRunTask}
        contentRefreshKey={contentRefreshKey}
      />
    </div>
  );
}
