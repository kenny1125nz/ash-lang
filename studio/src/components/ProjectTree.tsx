import { useCallback, useEffect, useRef, useState } from "react";
import { TreeNode } from "../types";
import { toDirName } from "../path-utils";

interface ProjectTreeProps {
  root: TreeNode | null;
  activeSelection: string | null;
  expandedPaths: Set<string>;
  onSelect: (path: string) => void;
  onToggleExpand: (path: string) => void;
  onContextMenu: (path: string, node: TreeNode, x: number, y: number) => void;
  onRunTask: (path: string, node: TreeNode) => void;
  containerFilter: string[];
  rootLabel?: string;
}

interface FlatEntry {
  path: string;
  node: TreeNode;
}

function buildFlatList(
  root: TreeNode | null,
  expandedPaths: Set<string>
): FlatEntry[] {
  if (!root) return [];
  const result: FlatEntry[] = [];
  function walk(node: TreeNode, prefix: string) {
    result.push({ path: prefix, node });
    if (node.children) {
      if (expandedPaths.has(prefix)) {
        node.children.forEach((child) => {
          const childPrefix = prefix ? `${prefix}/${toDirName(child.name)}` : toDirName(child.name);
          walk(child, childPrefix);
        });
      }
    }
  }
  walk(root, "");
  return result;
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

function filterRoot(root: TreeNode | null, containerFilter: string[], rootLabel?: string): TreeNode | null {
  if (!root || containerFilter.length === 0) return root;
  const lower = new Set(containerFilter.map((c) => c.toLowerCase()));
  const filtered = (root.children || []).filter(
    (c) => lower.has(c.name.toLowerCase())
  );
  return { ...root, name: rootLabel ?? root.name, children: filtered };
}

export function ProjectTree({
  root,
  activeSelection,
  expandedPaths,
  onSelect,
  onToggleExpand,
  onContextMenu,
  onRunTask,
  containerFilter,
  rootLabel,
}: ProjectTreeProps) {
  const filteredRoot = filterRoot(root, containerFilter, rootLabel);
  const containerRef = useRef<HTMLDivElement>(null);
  const flatList = buildFlatList(filteredRoot, expandedPaths);
  const [focusIdx, setFocusIdx] = useState(0);

  const activeIdx = activeSelection
    ? flatList.findIndex((f) => f.path === activeSelection)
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
            const entry = flatList[activeIdx];
            if (entry.node.children) {
              if (!expandedPaths.has(entry.path)) onToggleExpand(entry.path);
            }
          }
          break;
        case "ArrowLeft":
          e.preventDefault();
          if (activeIdx >= 0) {
            const entry = flatList[activeIdx];
            if (expandedPaths.has(entry.path) && entry.node.children) {
              onToggleExpand(entry.path);
            } else if (entry.path) {
              const parent = entry.path.lastIndexOf("/");
              onSelect(parent > 0 ? entry.path.slice(0, parent) : "");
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
        `[data-tree-path="${activeIdx}"]`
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
        prefix=""
        depth={0}
        parentContainer=""
        activeSelection={activeSelection}
        expandedPaths={expandedPaths}
        onSelect={onSelect}
        onToggleExpand={onToggleExpand}
        onContextMenu={onContextMenu}
        onRunTask={onRunTask}
        flatList={flatList}
      />
    </div>
  );
}

interface TreeNodeComponentProps {
  node: TreeNode;
  prefix: string;
  depth: number;
  parentContainer: string;
  activeSelection: string | null;
  expandedPaths: Set<string>;
  onSelect: (path: string) => void;
  onToggleExpand: (path: string) => void;
  onContextMenu: (path: string, node: TreeNode, x: number, y: number) => void;
  onRunTask: (path: string, node: TreeNode) => void;
  flatList: FlatEntry[];
}

function TreeNodeComponent({
  node,
  prefix,
  depth,
  parentContainer,
  activeSelection,
  expandedPaths,
  onSelect,
  onToggleExpand,
  onContextMenu,
  onRunTask,
  flatList,
}: TreeNodeComponentProps) {
  const isContainer = node.children !== undefined;
  const isExpanded = expandedPaths.has(prefix);
  const isSelected = activeSelection === prefix;
  const flatIdx = flatList.findIndex((f) => f.path === prefix);

  const isActionPlanLeaf = !isContainer && parentContainer === "Action-plan";
  const isActionPlanBranch = isContainer && node.name === "Action-plan";
  const isRunning = node.status === "running";
  const isPending = node.status === "pending";

  const handleClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    onSelect(prefix);
    if (isContainer) {
      const target = e.target as HTMLElement;
      if (target.closest(".tree-chevron")) onToggleExpand(prefix);
    }
  };

  const handleContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    onContextMenu(prefix, node, e.clientX, e.clientY);
  };

  const handleRunClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!isRunning && !isPending) {
      onRunTask(prefix, node);
    }
  };

  let aggIcon = "○";
  let aggPassed = 0;
  let aggTotal = 0;
  if (isActionPlanBranch) {
    const leaves = collectLeaves(node);
    const agg = aggregateStatus(leaves);
    aggIcon = agg.icon;
    aggPassed = agg.passed;
    aggTotal = agg.total;
  }

  if (isContainer) {
    return (
      <div>
        <div
          className={`tree-node tree-node--container ${isSelected ? "tree-node--selected" : ""}`}
          style={{ paddingLeft: `${8 + depth * 16}px` }}
          onClick={handleClick}
          onContextMenu={handleContextMenu}
          data-tree-path={flatIdx >= 0 ? flatIdx : undefined}
        >
          <span className={`tree-chevron${isExpanded ? " tree-chevron--expanded" : ""}`}>
            <svg viewBox="0 0 16 16" width="16" height="16">
              <path d="M6 4l4 4-4 4" stroke="currentColor" strokeWidth="1.5" fill="none" strokeLinecap="round" strokeLinejoin="round"/>
            </svg>
          </span>
          {isActionPlanBranch && (
            <span className="tree-status-icon">{aggIcon}</span>
          )}
          <span className="tree-label">{node.name}</span>
          {isActionPlanBranch && (
            <span className="tree-aggregate">[{aggPassed}/{aggTotal}]</span>
          )}
        </div>
        {isExpanded &&
          node.children!.map((child) => {
            const childPrefix = prefix ? `${prefix}/${toDirName(child.name)}` : toDirName(child.name);
            return (
              <TreeNodeComponent
                key={childPrefix}
                node={child}
                prefix={childPrefix}
                depth={depth + 1}
                parentContainer={node.name}
                activeSelection={activeSelection}
                expandedPaths={expandedPaths}
                onSelect={onSelect}
                onToggleExpand={onToggleExpand}
                onContextMenu={onContextMenu}
                onRunTask={onRunTask}
                flatList={flatList}
              />
            );
          })}
      </div>
    );
  }

  return (
    <div
      className={`tree-node tree-node--leaf ${isSelected ? "tree-node--selected" : ""}`}
      style={{ paddingLeft: `${8 + depth * 16}px` }}
      onClick={handleClick}
      onContextMenu={handleContextMenu}
      data-tree-path={flatIdx >= 0 ? flatIdx : undefined}
    >
      {isActionPlanLeaf && (
        <span className="tree-status-icon">{statusIcon(node.status)}</span>
      )}
      {!isActionPlanLeaf && (
        <span className="tree-file-icon">
          {node.name.endsWith(".md") ? (
            <svg viewBox="0 0 16 16" width="16" height="16">
              <path d="M3 2h6.5L13 5.5V14a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1z" fill="#519aba"/>
              <path d="M9.5 2v3.5H13L9.5 2z" fill="#e8e8e8"/>
              <path d="M5.5 8.5l2 2 2-2" stroke="#e8e8e8" strokeWidth="1.2" fill="none" strokeLinecap="round" strokeLinejoin="round"/>
              <path d="M7.5 10.5v-4" stroke="#e8e8e8" strokeWidth="1.2" fill="none" strokeLinecap="round"/>
            </svg>
          ) : (
            <svg viewBox="0 0 16 16" width="16" height="16">
              <path d="M3 2h6.5L13 5.5V14a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1z" fill="#858585"/>
              <path d="M9.5 2v3.5H13L9.5 2z" fill="#e8e8e8"/>
            </svg>
          )}
        </span>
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
