import { useState, useEffect, useCallback, useRef, useMemo, useLayoutEffect } from "react";
import { TreeNode } from "../types";
import { SectionNode } from "../markdown/parser";
import { store } from "../store/store";
import { MarkdownViewer } from "./MarkdownViewer";
import { MarkdownErrorBoundary } from "./MarkdownErrorBoundary";
import { InstructionBox } from "./InstructionBox";
import { WorkingOverlay } from "./WorkingOverlay";
import { ExecutionBanner } from "./ExecutionBanner";
import { MonitorSurface } from "./MonitorSurface";
import { ActorManagementPanel } from "./ActorManagementPanel";
import { toDirName } from "../path-utils";
import { ASHD_ORIGIN } from "../config";

interface MainContentProps {
  treeRoot: TreeNode | null;
  selectionPath: number[];
  projectId: string;
  contentRefreshKey: number;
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
const WORKING_TIMEOUT = 30000;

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

function findActorsContainerPath(root: TreeNode): number[] | null {
  function walk(node: TreeNode, path: number[]): number[] | null {
    if (node.name === "Actors" && node.children) return path;
    if (!node.children) return null;
    for (let i = 0; i < node.children.length; i++) {
      const result = walk(node.children[i], [...path, i]);
      if (result) return result;
    }
    return null;
  }
  return walk(root, []);
}

function isUnderPath(selectionPath: number[], containerPath: number[]): boolean {
  if (selectionPath.length <= containerPath.length) return false;
  for (let i = 0; i < containerPath.length; i++) {
    if (selectionPath[i] !== containerPath[i]) return false;
  }
  return true;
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

function getSectionPosition(): { top: number; left: number; width: number } | null {
  const el = document.querySelector(".markdown-section--selected");
  if (!el) return null;
  const rect = el.getBoundingClientRect();
  const viewer = document.querySelector(".markdown-viewer");
  if (!viewer) return { top: rect.bottom + 4, left: rect.left, width: rect.width };
  const viewerRect = viewer.getBoundingClientRect();
  return {
    top: rect.bottom - viewerRect.top + 4,
    left: 0,
    width: viewerRect.width,
  };
}

function getTextSelectionPosition(): { top: number; left: number; width: number } | null {
  const viewer = document.querySelector(".markdown-viewer");
  if (!viewer) return null;
  const viewerRect = viewer.getBoundingClientRect();
  return {
    top: 8,
    left: 0,
    width: viewerRect.width,
  };
}

interface InstructionPayload {
  filePath: string;
  lineRange: { start: number; end: number } | null;
  selectedText?: string;
  instruction: string;
}

export function MainContent({
  treeRoot,
  selectionPath,
  projectId,
  contentRefreshKey,
}: MainContentProps) {
  const [contentState, setContentState] = useState<ContentState>({ kind: "idle" });
  const prevKeyRef = useRef("");
  const scrollPosRef = useRef(0);

  const [selectedSection, setSelectedSection] = useState<SectionNode | null>(null);
  const [selectedText, setSelectedText] = useState<string | null>(null);
  const [showInstructBox, setShowInstructBox] = useState(false);
  const [instructPos, setInstructPos] = useState<{ top: number; left: number; width: number } | null>(null);
  const [working, setWorking] = useState(false);
  const [sectionWorking, setSectionWorking] = useState(false);
  const workingKeyRef = useRef(0);
  const contentRef = useRef<HTMLDivElement>(null);

  const selectedNode = treeRoot && selectionPath.length > 0
    ? walkToNode(treeRoot, selectionPath)
    : null;

  const actorsContainerPath = useMemo(() => treeRoot ? findActorsContainerPath(treeRoot) : null, [treeRoot]);
  const isActorFile = actorsContainerPath && isUnderPath(selectionPath, actorsContainerPath);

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
    prevKeyRef.current = "";
  }, [contentRefreshKey]);

  useLayoutEffect(() => {
    const viewer = document.querySelector(".markdown-viewer");
    if (viewer && scrollPosRef.current > 0) {
      viewer.scrollTop = scrollPosRef.current;
      scrollPosRef.current = 0;
    }
  }, [contentState]);

  useEffect(() => {
    if (!treeRoot || selectionPath.length === 0) {
      setContentState({ kind: "idle" });
      return;
    }
    const key = JSON.stringify(selectionPath);
    if (key === prevKeyRef.current) return;
    prevKeyRef.current = key;
    if (contentRefreshKey > 0) {
      const viewer = document.querySelector(".markdown-viewer");
      if (viewer) scrollPosRef.current = viewer.scrollTop;
    }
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
  }, [treeRoot, selectionPath, loadContent, projectId, contentRefreshKey]);

  // Clear working state when a WS patch arrives (contentRefreshKey increments)
  useEffect(() => {
    if (contentRefreshKey > 0) {
      setWorking(false);
      setSectionWorking(false);
    }
  }, [contentRefreshKey]);

  const handleSectionSelect = useCallback((section: SectionNode | null) => {
    setSelectedSection(section);
    setSelectedText(null);
    if (section) {
      setShowInstructBox(true);
    } else {
      setShowInstructBox(false);
    }
  }, []);

  const handleTextSelect = useCallback((text: string) => {
    setSelectedText(text);
    setSelectedSection(null);
    setShowInstructBox(true);
  }, []);

  const handleInstructionSubmit = useCallback(
    (instruction: string) => {
      setShowInstructBox(false);

      const filePath = computeFilePath();
      const lineRange = selectedSection
        ? { start: selectedSection.startLine, end: selectedSection.endLine }
        : null;

      const payload: InstructionPayload = { filePath, lineRange, selectedText: selectedText ?? undefined, instruction };
      console.log("instruction dispatch:", payload);

      const key = ++workingKeyRef.current;
      if (selectedSection) {
        setSectionWorking(true);
      } else {
        setWorking(true);
      }

      setTimeout(() => {
        if (workingKeyRef.current === key) {
          setWorking(false);
          setSectionWorking(false);
        }
      }, WORKING_TIMEOUT);
    },
    [selectedSection, selectedText]
  );

  const handleInstructionDismiss = useCallback(() => {
    setShowInstructBox(false);
  }, []);

  const handleTimeout = useCallback(() => {
    setWorking(false);
    setSectionWorking(false);
  }, []);

  useLayoutEffect(() => {
    if (selectedSection) {
      setInstructPos(getSectionPosition());
    } else if (selectedText) {
      setInstructPos(getTextSelectionPosition());
    } else {
      setInstructPos(null);
    }
  }, [selectedSection, selectedText]);

  function computeFilePath(): string {
    if (!treeRoot || selectionPath.length === 0) return "";
    const paths = getFetchPaths(treeRoot, selectionPath);
    return paths.length > 0 ? paths[0] : "";
  }

  if (!selectedNode) {
    return <div className="main-content"><p className="placeholder-text">{PLACEHOLDER_ROOT}</p></div>;
  }
  if (selectionPath.length === 0) {
    return <div className="main-content"><p className="placeholder-text">{PLACEHOLDER_ROOT}</p></div>;
  }
  if (selectedNode.children && PLACEHOLDER_CONTAINERS.has(selectedNode.name)) {
    if (selectedNode.name === "Action-plan" && treeRoot) {
      return (
        <div className="main-content main-content--viewer" ref={contentRef}>
          <MonitorSurface
            selectedNode={selectedNode}
            projectPath={projectId}
            treeRoot={treeRoot}
            onSelect={(path) => store.setActiveSelection(projectId, path)}
            onRunTask={async (path, node) => {
              // Reconstruct task path from tree root
              const parts: string[] = [];
              let current = treeRoot;
              for (let i = 0; i < path.length; i++) {
                current = current.children![path[i]];
                if (i < path.length - 1) parts.push(toDirName(current.name));
              }
              parts.push(node.name);
              const taskPath = `.ash/${parts.join("/")}`;
              try {
                const url = `${ASHD_ORIGIN}/projects/${encodeURIComponent(projectId)}/run`;
                await fetch(url, {
                  method: "POST",
                  headers: { "Content-Type": "application/json" },
                  body: JSON.stringify({ task_path: taskPath }),
                });
              } catch {}
            }}
          />
        </div>
      );
    }

    if (selectedNode.name === "Actors") {
      return (
        <div className="main-content main-content--viewer" ref={contentRef}>
          <ActorManagementPanel
            actorsNode={selectedNode}
            onSelectActor={(indexPath) => {
              store.setActiveSelection(projectId, indexPath);
            }}
            onBack={() => {}}
            assignmentData={{}}
            onAssignmentChange={(map) => {
              console.log("assignment change (stub):", map);
            }}
            projectPath={projectId}
          />
        </div>
      );
    }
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

  const bannerEl = selectedNode.last_run && selectedNode.status ? (
    <ExecutionBanner
      status={selectedNode.status}
      exitCode={selectedNode.last_run.exit_code ?? null}
      duration={
        selectedNode.last_run.started_at && selectedNode.last_run.finished_at
          ? new Date(selectedNode.last_run.finished_at).getTime() - new Date(selectedNode.last_run.started_at).getTime()
          : null
      }
      stderr={selectedNode.last_run.stderr ?? null}
    />
  ) : null;

  return (
    <div className="main-content main-content--viewer" ref={contentRef}>
      {isActorFile && actorsContainerPath && (
        <button className="btn btn--small back-to-actors" onClick={() => store.setActiveSelection(projectId, actorsContainerPath)}>
          ← Back to actors
        </button>
      )}
      {bannerEl}
      <MarkdownErrorBoundary rawContent={contentState.text}>
        <MarkdownViewer
          content={contentState.text}
          onSectionSelect={handleSectionSelect}
          onTextSelect={handleTextSelect}
        />
      </MarkdownErrorBoundary>

      {showInstructBox && instructPos && (
        <div
          className="instruct-box-container"
          style={{
            position: "absolute",
            top: `${instructPos.top}px`,
            left: `${instructPos.left}px`,
            width: `${instructPos.width}px`,
          }}
        >
          <InstructionBox
            onSubmit={handleInstructionSubmit}
            onDismiss={handleInstructionDismiss}
          />
        </div>
      )}

      {sectionWorking && (
        <div className="working-overlay-section">
          <WorkingOverlay timeout={WORKING_TIMEOUT} onTimeout={handleTimeout} />
        </div>
      )}

      {working && !sectionWorking && (
        <div className="main-content working-overlay-container">
          <WorkingOverlay timeout={WORKING_TIMEOUT} onTimeout={handleTimeout} />
        </div>
      )}
    </div>
  );
}
