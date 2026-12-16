import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import mermaid from "mermaid";
import { SectionNode, parseSections, getSectionByPath } from "../markdown/parser";
import { renderMarkdown } from "../markdown/renderer";

mermaid.initialize({
  startOnLoad: false,
  theme: "dark",
  themeVariables: {
    primaryColor: "#2d2d2d",
    primaryTextColor: "#cccccc",
    primaryBorderColor: "#3c3c3c",
    lineColor: "#858585",
    secondaryColor: "#252526",
    tertiaryColor: "#1e1e1e",
    background: "#1e1e1e",
    mainBkg: "#2d2d2d",
    nodeBorder: "#3c3c3c",
    clusterBkg: "#252526",
    clusterBorder: "#3c3c3c",
    titleColor: "#cccccc",
    edgeLabelBackground: "#252526",
    nodeTextColor: "#cccccc",
  },
});

interface MarkdownViewerProps {
  content: string;
  onSectionSelect?: (section: SectionNode | null) => void;
  onTextSelect?: (text: string) => void;
}

export function MarkdownViewer({ content, onSectionSelect, onTextSelect }: MarkdownViewerProps) {
  const [selectedPath, setSelectedPath] = useState<number[] | null>(null);
  const containerRef = useRef<HTMLDivElement>(null);
  const sections = useMemo(() => parseSections(content), [content]);

  const handleSectionClick = useCallback(
    (path: number[], e: React.MouseEvent) => {
      e.stopPropagation();
      const sel = window.getSelection();
      if (sel) sel.removeAllRanges();
      setSelectedPath(path);
      const node = getSectionByPath(sections, path);
      onSectionSelect?.(node ?? null);
    },
    [sections, onSectionSelect]
  );

  const handleDeselect = useCallback(() => {
    const sel = window.getSelection();
    if (sel && !sel.isCollapsed) return;
    setSelectedPath(null);
    onSectionSelect?.(null);
  }, [onSectionSelect]);

  const handleMouseUp = useCallback((e: React.MouseEvent) => {
    const target = e.target as HTMLElement;
    if (target.closest(".markdown-heading-area")) return;

    const selection = window.getSelection();
    const text = selection?.toString().trim();
    if (text) {
      setSelectedPath(null);
      onSectionSelect?.(null);
      onTextSelect?.(text);
    }
  }, [onTextSelect, onSectionSelect]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") handleDeselect();
    };
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [handleDeselect]);

  useEffect(() => {
    if (!containerRef.current) return;
    const items = containerRef.current.querySelectorAll<HTMLElement>(".mermaid");
    if (items.length > 0) {
      mermaid.run({ nodes: Array.from(items) }).catch(() => {});
    }
  }, [content]);

  return (
    <div className="markdown-viewer" ref={containerRef} onClick={handleDeselect} onMouseUp={handleMouseUp}>
      {sections.map((section, idx) => (
        <SectionRenderer
          key={section.heading + idx}
          section={section}
          path={[idx]}
          content={content}
          selectedPath={selectedPath}
          onSectionClick={handleSectionClick}
        />
      ))}
    </div>
  );
}

function isSelected(path: number[], selectedPath: number[] | null): boolean {
  if (!selectedPath) return false;
  if (path.length > selectedPath.length) {
    const p = selectedPath;
    const c = path;
    for (let i = 0; i < p.length; i++) {
      if (p[i] !== c[i]) return false;
    }
    return true;
  }
  for (let i = 0; i < path.length; i++) {
    if (selectedPath[i] !== path[i]) return false;
  }
  return true;
}

function extractBody(content: string, section: SectionNode): string {
  const lines = content.split("\n");
  const startIdx = section.startLine;
  const endIdx = section.endLine - 1;
  const firstChild = section.children[0];
  const bodyEndIdx = firstChild
    ? firstChild.startLine - 2
    : endIdx;
  if (startIdx > bodyEndIdx) return "";
  return lines.slice(startIdx, bodyEndIdx + 1).join("\n");
}

function renderHeading(level: number, text: string): React.ReactNode {
  const Tag = `h${level}` as keyof JSX.IntrinsicElements;
  return <Tag className="markdown-heading">{text}</Tag>;
}

function SectionRenderer({
  section,
  path,
  content,
  selectedPath,
  onSectionClick,
}: {
  section: SectionNode;
  path: number[];
  content: string;
  selectedPath: number[] | null;
  onSectionClick: (path: number[], e: React.MouseEvent) => void;
}) {
  const selected = isSelected(path, selectedPath);
  const bodyText = useMemo(() => extractBody(content, section), [content, section]);
  const bodyHtml = useMemo(
    () => renderMarkdown(bodyText),
    [bodyText]
  );

  return (
    <div>
      <section
        className={`markdown-section${selected ? " markdown-section--selected" : ""}`}
        data-heading={section.heading}
        data-lines={`${section.startLine}-${section.endLine}`}
        data-section-path={path.join("-")}
      >
        <div
          className="markdown-heading-area"
          onClick={(e) => onSectionClick(path, e)}
        >
          {renderHeading(section.level, section.heading)}
        </div>
        <div
          className="markdown-body"
          dangerouslySetInnerHTML={{ __html: bodyHtml }}
        />
      </section>
      {section.children.length > 0 && (
        <div className="markdown-children">
          {section.children.map((child, i) => (
            <SectionRenderer
              key={child.heading + i}
              section={child}
              path={[...path, i]}
              content={content}
              selectedPath={selectedPath}
              onSectionClick={onSectionClick}
            />
          ))}
        </div>
      )}
    </div>
  );
}
