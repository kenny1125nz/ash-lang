import { useCallback, useEffect, useRef, useState } from "react";
import { TreeNode } from "../types";

interface ProjectTreeProps {
  root: TreeNode | null;
  activeSelection: number[] | null;
  expandedPaths: Set<string>;
  onSelect: (path: number[]) => void;
  onToggleExpand: (path: number[]) => void;
  onContextMenu: (path: number[], node: TreeNode, x: number, y: number) => void;
  onRunTask: (path: number[], node: TreeNode) => void;
  onRunAll: (leaves: { path: number[]; node: TreeNode }[]) => void;
  containerFilter?: string[];
}

interface FlatEntry {
  path: number[];
  node: TreeNode;
}

function buildFlatList(
  root: TreeNode | null,
  expandedPaths: Set<string>
): FlatEntry[] {
  if (!root) return [];
  const result: FlatEntry[] = [];
  function walk(node: TreeNode, path: number[]) {
    result.push({ path, node });
    if (node.children) {
      const key = JSON.stringify(path);
      if (expandedPaths.has(key)) {
        node.children.forEach((child, i) => walk(child, [...path, i]));
      }
    }
  }
  walk(root, []);
  return result;
}

function arePathsEqual(a: number[], b: number[]): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) {
    if (a[i] !== b[i]) return false;
  }
  return true;
}

const STATUS_ICONS: Record<string, string> = {
  pending: "⟳",
  running: "⟳",
  passed: "✓",
  failed: "✗",
};

function statusIcon(status: string | undefined): string {
  return status ? STATUS_ICONS[status] || "" : "○";
}

function aggregateStatus(leaves: { status: string | undefined }[]): {
  icon: string;
  passed: number;
  total: number;
} {
  let passed = 0;
  let total = 0;
  let hasRunning = false;
  let hasFailed = false;
  for (const lf of leaves) {
    total++;
    if (lf.status === "passed") passed++;
    if (lf.status === "running") hasRunning = true;
    if (lf.status === "failed") hasFailed = true;
  }
  let icon: string;
  if (hasRunning) icon = "⟳";
  else if (hasFailed) icon = "✗";
  else if (passed === total) icon = "✓";
  else icon = "○";
  return { icon, passed, total };
}

function collectLeaves(node: TreeNode): { status: string | undefined }[] {
  if (!node.children) return [{ status: node.status }];
  const result: { status: string | undefined }[] = [];
  for (const child of node.children) {
    result.push(...collectLeaves(child));
  }
  return result;
}

function buildLeafEntries(node: TreeNode, path: number[]): { path: number[]; node: TreeNode }[] {
  if (!node.children) return [{ path, node }];
  const result: { path: number[]; node: TreeNode }[] = [];
  for (let i = 0; i < node.children.length; i++) {
    result.push(...buildLeafEntries(node.children[i], [...path, i]));
  }
  return result;
}

function filterRoot(root: TreeNode | null, containerFilter?: string[]): TreeNode | null {
  if (!root || !containerFilter || containerFilter.length === 0) return root;
  const lower = new Set(containerFilter.map((c) => c.toLowerCase()));
  const filtered = (root.children || []).filter(
    (c) => lower.has(c.name.toLowerCase())
  );
  return { ...root, children: filtered };
}

export function ProjectTree({
  root,
  activeSelection,
  expandedPaths,
  onSelect,
  onToggleExpand,
  onContextMenu,
  onRunTask,
  onRunAll,
  containerFilter,
}: ProjectTreeProps) {
  const filteredRoot = filterRoot(root, containerFilter);
  const containerRef = useRef<HTMLDivElement>(null);
  const flatList = buildFlatList(filteredRoot, expandedPaths);
  const activeKey = activeSelection ? JSON.stringify(activeSelection) : null;
  const [focusIdx, setFocusIdx] = useState(0);

  const activeIdx = activeKey
    ? flatList.findIndex((f) => JSON.stringify(f.path) === activeKey)
    : -1;

  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (flatList.length === 0) return;
      let idx = focusIdx;
      switch (e.key) {
        case "ArrowDown":
          e.preventDefault();
          idx = Math.min(focusIdx + 1, flatList.length - 1);
          setFocusIdx(idx);
          onSelect(flatList[idx].path);
          break;
        case "ArrowUp":
          e.preventDefault();
          idx = Math.max(focusIdx - 1, 0);
          setFocusIdx(idx);
          onSelect(flatList[idx].path);
          break;
        case "ArrowRight":
          e.preventDefault();
          if (activeIdx >= 0) {
            const node = flatList[activeIdx];
            if (node.node.children) {
              const key = JSON.stringify(node.path);
              if (!expandedPaths.has(key)) onToggleExpand(node.path);
            }
          }
          break;
        case "ArrowLeft":
          e.preventDefault();
          if (activeIdx >= 0) {
            const node = flatList[activeIdx];
            const key = JSON.stringify(node.path);
            if (expandedPaths.has(key) && node.node.children) {
              onToggleExpand(node.path);
            } else if (node.path.length > 0) {
              onSelect(node.path.slice(0, -1));
            }
          }
          break;
        case "Enter":
          e.preventDefault();
          if (focusIdx >= 0 && focusIdx < flatList.length) {
            onSelect(flatList[focusIdx].path);
          }
          break;
      }
    },
    [flatList, activeIdx, focusIdx, expandedPaths, onSelect, onToggleExpand]
  );

  useEffect(() => {
    if (activeIdx >= 0 && containerRef.current) {
      const el = containerRef.current.querySelector(
        `[data-tree-index="${activeIdx}"]`
      );
      if (el && typeof (el as HTMLElement).scrollIntoView === "function") {
        (el as HTMLElement).scrollIntoView({ block: "nearest" });
      }
    }
  }, [activeIdx]);

  if (!filteredRoot) {
    return <div className="tree-root">No project open</div>;
  }

  return (
    <div
      className="tree-container"
      ref={containerRef}
      tabIndex={0}
      onKeyDown={handleKeyDown}
    >
      <TreeNodeComponent
        node={filteredRoot}
        path={[]}
        depth={0}
        parentContainer=""
        activeSelection={activeSelection}
        expandedPaths={expandedPaths}
        onSelect={onSelect}
        onToggleExpand={onToggleExpand}
        onContextMenu={onContextMenu}
        onRunTask={onRunTask}
        onRunAll={onRunAll}
        flatList={flatList}
      />
    </div>
  );
}

interface TreeNodeComponentProps {
  node: TreeNode;
  path: number[];
  depth: number;
  parentContainer: string;
  activeSelection: number[] | null;
  expandedPaths: Set<string>;
  onSelect: (path: number[]) => void;
  onToggleExpand: (path: number[]) => void;
  onContextMenu: (path: number[], node: TreeNode, x: number, y: number) => void;
  onRunTask: (path: number[], node: TreeNode) => void;
  onRunAll: (leaves: { path: number[]; node: TreeNode }[]) => void;
  flatList: FlatEntry[];
}

function TreeNodeComponent({
  node,
  path,
  depth,
  parentContainer,
  activeSelection,
  expandedPaths,
  onSelect,
  onToggleExpand,
  onContextMenu,
  onRunTask,
  onRunAll,
  flatList,
}: TreeNodeComponentProps) {
  const isContainer = node.children !== undefined;
  const expandedKey = JSON.stringify(path);
  const isExpanded = expandedPaths.has(expandedKey);
  const isSelected =
    activeSelection !== null && arePathsEqual(activeSelection, path);
  const flatIdx = flatList.findIndex((f) => arePathsEqual(f.path, path));

  const isActionPlanLeaf = !isContainer && parentContainer === "Action-plan";
  const isActionPlanBranch = isContainer && node.name === "Action-plan";
  const isRunning = node.status === "running";
  const isPending = node.status === "pending";

  const handleClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    onSelect(path);
    if (isContainer) {
      const target = e.target as HTMLElement;
      if (target.closest(".tree-chevron")) onToggleExpand(path);
    }
  };

  const handleContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    onContextMenu(path, node, e.clientX, e.clientY);
  };

  const handleRunClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!isRunning && !isPending) {
      onRunTask(path, node);
    }
  };

  // Aggregate for branches
  let aggIcon = "○";
  let aggPassed = 0;
  let aggTotal = 0;
  let hasDescendantRunning = false;
  let descendantLeaves: { path: number[]; node: TreeNode }[] = [];
  if (isActionPlanBranch) {
    const leaves = collectLeaves(node);
    const agg = aggregateStatus(leaves);
    aggIcon = agg.icon;
    aggPassed = agg.passed;
    aggTotal = agg.total;
    hasDescendantRunning = leaves.some((l) => l.status === "running");
    // Build full leaf entries for Run all
    descendantLeaves = buildLeafEntries(node, path);
  }

  const handleRunAllClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!hasDescendantRunning && descendantLeaves.length > 0) {
      onRunAll(descendantLeaves);
    }
  };

  if (isContainer) {
    return (
      <div>
        <div
          className={`tree-node tree-node--container ${isSelected ? "tree-node--selected" : ""}`}
          style={{ paddingLeft: `${8 + depth * 16}px` }}
          onClick={handleClick}
          onContextMenu={handleContextMenu}
          data-tree-index={flatIdx >= 0 ? flatIdx : undefined}
        >
          <span className="tree-chevron">{isExpanded ? "▼" : "▶"}</span>
          {isActionPlanBranch && (
            <span className="tree-status-icon">{aggIcon}</span>
          )}
          <span className="tree-label">{node.name}</span>
          {isActionPlanBranch && (
            <span className="tree-aggregate">[{aggPassed}/{aggTotal}]</span>
          )}
          {isActionPlanBranch && (
            <button
              className={`tree-run-btn tree-run-all-btn${hasDescendantRunning ? " tree-run-btn--running" : ""}`}
              onClick={handleRunAllClick}
              disabled={hasDescendantRunning || aggTotal === 0}
              title={hasDescendantRunning ? "Running..." : "Run all"}
            >
              {hasDescendantRunning ? "⟳" : "▶"} Run all
            </button>
          )}
        </div>
        {isExpanded &&
          node.children!.map((child, i) => (
            <TreeNodeComponent
              key={[...path, i].join("-")}
              node={child}
              path={[...path, i]}
              depth={depth + 1}
              parentContainer={node.name}
              activeSelection={activeSelection}
              expandedPaths={expandedPaths}
              onSelect={onSelect}
              onToggleExpand={onToggleExpand}
              onContextMenu={onContextMenu}
              onRunTask={onRunTask}
              onRunAll={onRunAll}
              flatList={flatList}
            />
          ))}
      </div>
    );
  }

  return (
    <div
      className={`tree-node tree-node--leaf ${isSelected ? "tree-node--selected" : ""}`}
      style={{ paddingLeft: `${8 + depth * 16}px` }}
      onClick={handleClick}
      onContextMenu={handleContextMenu}
      data-tree-index={flatIdx >= 0 ? flatIdx : undefined}
    >
      {isActionPlanLeaf && (
        <span className="tree-status-icon">{statusIcon(node.status)}</span>
      )}
      <span className="tree-label">{node.name}</span>
      {isActionPlanLeaf && (
        <button
          className={`tree-run-btn${isRunning || isPending ? " tree-run-btn--running" : ""}`}
          onClick={handleRunClick}
          disabled={isRunning || isPending}
          title={isRunning ? "Running..." : isPending ? "Pending..." : "Run"}
        >
          {(isRunning || isPending) ? "⟳" : "▶"}
        </button>
      )}
    </div>
  );
}
