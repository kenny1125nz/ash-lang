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
  selectionPath: string;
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

function walkPath(root: TreeNode, path: string): TreeNode | null {
  if (!path) return root;
  const parts = path.split("/");
  let node: TreeNode | null = root;
  for (const part of parts) {
    if (!node?.children) return null;
    node = node.children.find((c) => toDirName(c.name) === part) || null;
  }
  return node;
}

function findActorsContainerPath(root: TreeNode): string | null {
  function walk(node: TreeNode, prefix: string): string | null {
    if (node.name === "Actors" && node.children) return prefix;
    if (!node.children) return null;
    for (const child of node.children) {
      const childPrefix = prefix ? `${prefix}/${toDirName(child.name)}` : toDirName(child.name);
      const result = walk(child, childPrefix);
      if (result) return result;
    }
    return null;
  }
  return walk(root, "");
}

function isUnderPath(selectionPath: string, containerPath: string): boolean {
  if (!selectionPath || !containerPath) return false;
  return selectionPath.startsWith(containerPath + "/") || selectionPath === containerPath;
}

function getFetchPaths(root: TreeNode, selection: string): string[] {
  if (!selection) return [];
  const parts = selection.split("/");
  const node = walkPath(root, selection);
  if (!node) return [];
  const isFile = !node.children;
  if (isFile) {
    const fileName = parts.pop()!;
    const prefix = parts.length > 0 ? `.ash/${parts.join("/")}` : ".ash";
    return [`${prefix}/${fileName}`];
  }
  const prefix = `.ash/${parts.join("/")}`;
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
  const sel = window.getSelection();
  if (!sel || sel.isCollapsed || !sel.rangeCount) return null;
  let rect: DOMRect | undefined;
  try {
    rect = sel.getRangeAt(0).getBoundingClientRect();
  } catch {}
  if (!rect) return null;
  const viewer = document.querySelector(".main-content--viewer");
  if (!viewer) return null;
  const viewerRect = viewer.getBoundingClientRect();
  return {
    top: rect.bottom - viewerRect.top + 4,
    left: rect.left - viewerRect.left,
    width: Math.min(rect.width, viewerRect.width * 0.5),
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

  const selectedNode = treeRoot && selectionPath
    ? walkPath(treeRoot, selectionPath)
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
    if (!treeRoot || !selectionPath) {
      setContentState({ kind: "idle" });
      return;
    }
    if (selectionPath === prevKeyRef.current) return;
    prevKeyRef.current = selectionPath;
    setSelectedSection(null);
    setSelectedText(null);
    setShowInstructBox(false);
    setInstructPos(null);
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
    async (instruction: string) => {
      setShowInstructBox(false);

      const filePath = computeFilePath();
      const lineRange = selectedSection
        ? { start: selectedSection.startLine, end: selectedSection.endLine }
        : null;

      setWorking(true);

      try {
        await fetch(`${ASHD_ORIGIN}/projects/${encodeURIComponent(projectId)}/instruct`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            file_path: filePath,
            line_range: lineRange,
            instruction,
          }),
        });
      } catch {
        // Network error — working overlay will time out
      }

      const key = ++workingKeyRef.current;
      setTimeout(() => {
        if (workingKeyRef.current === key) {
          setWorking(false);
          setSectionWorking(false);
        }
      }, WORKING_TIMEOUT);
    },
    [selectedSection, selectedText, projectId]
  );

  const handleInstructionDismiss = useCallback(() => {
    setShowInstructBox(false);
  }, []);

  const handleTimeout = useCallback(() => {
    setWorking(false);
    setSectionWorking(false);
  }, []);

  const updatePosition = useCallback(() => {
    if (selectedSection) {
      setInstructPos(getSectionPosition());
    } else if (selectedText) {
      setInstructPos(getTextSelectionPosition());
    } else {
      setInstructPos(null);
    }
  }, [selectedSection, selectedText]);

  useLayoutEffect(() => {
    updatePosition();
  }, [updatePosition]);

  useLayoutEffect(() => {
    if (!selectedText && !selectedSection) return;
    const viewer = document.querySelector(".main-content--viewer");
    if (!viewer) return;
    const onScroll = () => updatePosition();
    viewer.addEventListener("scroll", onScroll);
    return () => viewer.removeEventListener("scroll", onScroll);
  }, [selectedText, selectedSection, updatePosition]);

  function computeFilePath(): string {
    if (!treeRoot || !selectionPath) return "";
    const paths = getFetchPaths(treeRoot, selectionPath);
    return paths.length > 0 ? paths[0] : "";
  }

  if (!selectedNode) {
    return <div className="main-content"><p className="placeholder-text">{PLACEHOLDER_ROOT}</p></div>;
  }
  if (!selectionPath) {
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
            onSelect={(path) => {
              // path is already a string path from MonitorSurface
              store.setActiveSelection(projectId, path);
            }}
            onRunTask={async (path, node) => {
              const taskPath = `.ash/${path}`;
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
            onSelectActor={(path) => {
              store.setActiveSelection(projectId, path);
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

      <div
        className="instruct-box-container"
        style={{
          display: showInstructBox && instructPos ? undefined : "none",
          position: "absolute",
          top: instructPos ? `${instructPos.top}px` : "0",
          left: instructPos ? `${instructPos.left}px` : "0",
          width: instructPos ? `${instructPos.width}px` : "0",
        }}
      >
        <InstructionBox
          onSubmit={handleInstructionSubmit}
          onDismiss={handleInstructionDismiss}
        />
      </div>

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
