import { useState, useCallback } from "react";
import { TreeNode, Tab } from "../types";
import { ProjectTree } from "./ProjectTree";
import { MainContent } from "./MainContent";
import { store } from "../store/store";

interface TreeContentPanelProps {
  activeTab: Tab;
  containerFilter: string[];
  rootLabel: string;
  onContextMenu: (path: string, node: TreeNode, x: number, y: number) => void;
  onRunTask: (path: string, node: TreeNode) => void;
  contentRefreshKey: number;
}

export function TreeContentPanel({
  activeTab,
  containerFilter,
  rootLabel,
  onContextMenu,
  onRunTask,
  contentRefreshKey,
}: TreeContentPanelProps) {
  const [treeWidth, setTreeWidth] = useState(260);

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

  return (
    <div
      className="tree-content-panel"
      style={{ "--tree-width": `${treeWidth}px` } as React.CSSProperties}
    >
      <div className="tree-panel">
        <ProjectTree
          root={activeTab.treeRoot}
          activeSelection={activeTab.activeSelection}
          expandedPaths={activeTab.expandedPaths}
          containerFilter={containerFilter}
          rootLabel={rootLabel}
          onSelect={(path) => store.setActiveSelection(activeTab.id, path)}
          onToggleExpand={(path) => {
            const next = new Set(activeTab.expandedPaths);
            if (next.has(path)) next.delete(path);
            else next.add(path);
            store.setExpandedPaths(activeTab.id, next);
          }}
          onContextMenu={onContextMenu}
          onRunTask={onRunTask}
        />
      </div>
      <div className="resize-handle" onMouseDown={handleResizeMouseDown} />
      <MainContent
        treeRoot={activeTab.treeRoot}
        selectionPath={activeTab.activeSelection || ""}
        projectId={activeTab.projectPath}
        contentRefreshKey={contentRefreshKey}
      />
    </div>
  );
}
