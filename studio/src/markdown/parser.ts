export interface SectionNode {
  heading: string;
  level: number;
  startLine: number;
  endLine: number;
  children: SectionNode[];
}

export function parseSections(markdown: string): SectionNode[] {
  const lines = markdown.split("\n");
  const roots: SectionNode[] = [];
  const stack: { node: SectionNode; level: number }[] = [];
  let inCodeBlock = false;

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const trimmed = line.trim();

    if (/^```/.test(trimmed)) {
      inCodeBlock = !inCodeBlock;
      continue;
    }

    if (!inCodeBlock) {
      const match = line.match(/^(#{1,6})\s+(.+)$/);
      if (match) {
        const level = match[1].length;
        const heading = match[2].trim();

        while (stack.length > 0 && stack[stack.length - 1].level >= level) {
          const prev = stack.pop()!;
          prev.node.endLine = i;
        }

        const node: SectionNode = {
          heading,
          level,
          startLine: i + 1,
          endLine: lines.length,
          children: [],
        };

        if (stack.length > 0) {
          stack[stack.length - 1].node.children.push(node);
        } else {
          roots.push(node);
        }

        stack.push({ node, level });
      }
    }
  }

  while (stack.length > 0) {
    const item = stack.pop()!;
    item.node.endLine = lines.length;
  }

  return roots;
}

export function getSectionByPath(
  sections: SectionNode[],
  path: number[]
): SectionNode | null {
  let current: SectionNode | null = null;
  let list: SectionNode[] = sections;
  for (const idx of path) {
    if (idx < 0 || idx >= list.length) return null;
    current = list[idx];
    list = current.children;
  }
  return current;
}
