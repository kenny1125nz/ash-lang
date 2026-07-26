import { useCallback, useEffect, useRef, useState } from "react";
import { TreeNode } from "../types";

interface ProjectTreeProps {
  root: TreeNode | null;
  activeSelection: number[] | null;
  expandedPaths: Set<string>;
  onSelect: (path: number[]) => void;
  onToggleExpand: (path: number[]) => void;
  onContextMenu: (path: number[], node: TreeNode, x: number, y: number) => void;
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

export function ProjectTree({
  root,
  activeSelection,
  expandedPaths,
  onSelect,
  onToggleExpand,
  onContextMenu,
}: ProjectTreeProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const flatList = buildFlatList(root, expandedPaths);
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
              if (!expandedPaths.has(key)) {
                onToggleExpand(node.path);
              }
            }
          } else if (focusIdx >= 0 && focusIdx < flatList.length) {
            const node = flatList[focusIdx];
            if (node.node.children) {
              const key = JSON.stringify(node.path);
              if (!expandedPaths.has(key)) {
                onToggleExpand(node.path);
              }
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
          } else if (focusIdx >= 0 && focusIdx < flatList.length) {
            const node = flatList[focusIdx];
            const key = JSON.stringify(node.path);
            if (expandedPaths.has(key) && node.node.children) {
              onToggleExpand(node.path);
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

  if (!root) {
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
        node={root}
        path={[]}
        depth={0}
        activeSelection={activeSelection}
        expandedPaths={expandedPaths}
        onSelect={onSelect}
        onToggleExpand={onToggleExpand}
        onContextMenu={onContextMenu}
        flatList={flatList}
      />
    </div>
  );
}

interface TreeNodeComponentProps {
  node: TreeNode;
  path: number[];
  depth: number;
  activeSelection: number[] | null;
  expandedPaths: Set<string>;
  onSelect: (path: number[]) => void;
  onToggleExpand: (path: number[]) => void;
  onContextMenu: (path: number[], node: TreeNode, x: number, y: number) => void;
  flatList: FlatEntry[];
}

function TreeNodeComponent({
  node,
  path,
  depth,
  activeSelection,
  expandedPaths,
  onSelect,
  onToggleExpand,
  onContextMenu,
  flatList,
}: TreeNodeComponentProps) {
  const isContainer = node.children !== undefined;
  const expandedKey = JSON.stringify(path);
  const isExpanded = expandedPaths.has(expandedKey);
  const isSelected =
    activeSelection !== null && arePathsEqual(activeSelection, path);

  const flatIdx = flatList.findIndex((f) =>
    arePathsEqual(f.path, path)
  );

  const handleClick = (e: React.MouseEvent) => {
    e.stopPropagation();
    onSelect(path);
    if (isContainer) {
      const target = e.target as HTMLElement;
      if (target.closest(".tree-chevron")) {
        onToggleExpand(path);
      }
    }
  };

  const handleContextMenu = (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    onContextMenu(path, node, e.clientX, e.clientY);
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
          <span className="tree-label">{node.name}</span>
        </div>
        {isExpanded &&
          node.children!.map((child, i) => (
            <TreeNodeComponent
              key={[...path, i].join("-")}
              node={child}
              path={[...path, i]}
              depth={depth + 1}
              activeSelection={activeSelection}
              expandedPaths={expandedPaths}
              onSelect={onSelect}
              onToggleExpand={onToggleExpand}
              onContextMenu={onContextMenu}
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
      <span className="tree-label">{node.name}</span>
    </div>
  );
}
