import { useState, useEffect, useCallback, useRef } from "react";
import { TreeNode } from "../types";
import { store } from "../store/store";
import { MarkdownViewer } from "./MarkdownViewer";
import { MarkdownErrorBoundary } from "./MarkdownErrorBoundary";
import { toDirName } from "../path-utils";
import { ASHD_ORIGIN } from "../config";

interface MainContentProps {
  treeRoot: TreeNode | null;
  selectionPath: number[];
  projectId: string;
}

type ContentState =
  | { kind: "idle" }
  | { kind: "loading" }
  | { kind: "content"; text: string }
  | { kind: "error"; message: string };

const PLACEHOLDER_ROOT = "Select a file to view";
const PLACEHOLDER_BRANCH = "Monitor surface — Phase 4";
const PLACEHOLDER_ACTORS = "Actor management — Phase 5";
const PLACEHOLDER_QUALITY = "Quality dashboard — Phase 6";

const PLACEHOLDER_CONTAINERS = new Set(["Action-plan", "Actors", "Quality"]);

function placeholderFor(name: string): string {
  switch (name) {
    case "Action-plan": return PLACEHOLDER_BRANCH;
    case "Actors": return PLACEHOLDER_ACTORS;
    case "Quality": return PLACEHOLDER_QUALITY;
    default: return PLACEHOLDER_ROOT;
  }
}

function walkToNode(root: TreeNode, path: number[]): TreeNode | null {
  let node = root;
  for (const idx of path) {
    if (!node.children || idx >= node.children.length) return null;
    node = node.children[idx];
  }
  return node;
}

function getFetchPaths(root: TreeNode, selection: number[]): string[] {
  if (selection.length === 0) return [];

  let node = root;
  for (const idx of selection) {
    if (!node.children) return [];
    node = node.children[idx];
  }

  const dirs: string[] = [];
  let current = root;
  for (let i = 0; i < selection.length; i++) {
    current = current.children![selection[i]];
    dirs.push(toDirName(current.name));
  }

  const isFile = !node.children;

  if (isFile) {
    const fileName = dirs.pop()!;
    const prefix = dirs.length > 0 ? `.ash/${dirs.join("/")}` : ".ash";
    return [`${prefix}/${fileName}`];
  }

  const prefix = `.ash/${dirs.join("/")}`;
  return node.children!
    .filter((child) => !child.children)
    .map((child) => `${prefix}/${child.name}`);
}

function cachePath(projectId: string, path: string): string {
  return `${projectId}::${path}`;
}

export function MainContent({
  treeRoot,
  selectionPath,
  projectId,
}: MainContentProps) {
  const [contentState, setContentState] = useState<ContentState>({ kind: "idle" });
  const prevKeyRef = useRef("");

  const selectedNode = treeRoot && selectionPath.length > 0
    ? walkToNode(treeRoot, selectionPath)
    : null;

  const loadContent = useCallback(
    async (paths: string[]) => {
      const results: string[] = [];

      for (const path of paths) {
        const ck = cachePath(projectId, path);
        const cached = store.contentCache[ck];
        if (cached) {
          results.push(cached);
          continue;
        }

        setContentState({ kind: "loading" });

        try {
          const url = `${ASHD_ORIGIN}/projects/${encodeURIComponent(projectId)}/file?path=${encodeURIComponent(path)}`;
          const res = await fetch(url);

          if (!res.ok) {
            const body = await res.json().catch(() => ({ error: res.statusText }));
            setContentState({ kind: "error", message: body.error || "Failed to load file" });
            return;
          }

          const text = await res.text();
          store.setContentCache(ck, text);
          store.setAshdConnected(true);
          results.push(text);
        } catch {
          store.setAshdConnected(false);
          setContentState({
            kind: "error",
            message: "Cannot connect to ashd. Check that the server is running.",
          });
          return;
        }
      }

      if (results.length > 0) {
        setContentState({ kind: "content", text: results.join("\n") });
      } else {
        setContentState({ kind: "error", message: "No content found" });
      }
    },
    [projectId]
  );

  useEffect(() => {
    if (!treeRoot || selectionPath.length === 0) {
      setContentState({ kind: "idle" });
      return;
    }

    const key = JSON.stringify(selectionPath);
    if (key === prevKeyRef.current) return;
    prevKeyRef.current = key;

    const paths = getFetchPaths(treeRoot, selectionPath);
    if (paths.length === 0) {
      setContentState({ kind: "idle" });
      return;
    }

    if (paths.every((p) => store.contentCache[cachePath(projectId, p)])) {
      const text = paths.map((p) => store.contentCache[cachePath(projectId, p)]).join("\n");
      setContentState({ kind: "content", text });
      return;
    }

    loadContent(paths);
  }, [treeRoot, selectionPath, loadContent]);

  if (!selectedNode) {
    return <div className="main-content"><p className="placeholder-text">{PLACEHOLDER_ROOT}</p></div>;
  }

  if (selectionPath.length === 0) {
    return <div className="main-content"><p className="placeholder-text">{PLACEHOLDER_ROOT}</p></div>;
  }

  if (selectedNode.children && PLACEHOLDER_CONTAINERS.has(selectedNode.name)) {
    return <div className="main-content"><p className="placeholder-text">{placeholderFor(selectedNode.name)}</p></div>;
  }

  if (contentState.kind === "loading") {
    return <div className="main-content main-content--loading"><span className="loading-indicator">Loading...</span></div>;
  }

  if (contentState.kind === "error") {
    return <div className="main-content"><p className="content-error">{contentState.message}</p></div>;
  }

  if (contentState.kind === "idle") {
    return <div className="main-content"><p className="placeholder-text">{PLACEHOLDER_ROOT}</p></div>;
  }

  return (
    <div className="main-content main-content--viewer">
      <MarkdownErrorBoundary rawContent={contentState.text}>
        <MarkdownViewer content={contentState.text} />
      </MarkdownErrorBoundary>
    </div>
  );
}
