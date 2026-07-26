import { describe, it, expect } from "vitest";
import { parseSections } from "./parser";

describe("parseSections", () => {
  it("parses heading hierarchy and line anchoring", () => {
    const md =
      "# Root\n\nroot body\n## Child\n\nchild body\n### Grandchild\n\ngc body\n# Root2\n\nr2 body";
    const sections = parseSections(md);

    expect(sections.length).toBe(2);
    expect(sections[0].heading).toBe("Root");
    expect(sections[0].level).toBe(1);
    expect(sections[0].startLine).toBe(1);

    expect(sections[0].children.length).toBe(1);
    expect(sections[0].children[0].heading).toBe("Child");
    expect(sections[0].children[0].level).toBe(2);
    expect(sections[0].children[0].startLine).toBe(4);

    expect(sections[0].children[0].children.length).toBe(1);
    expect(sections[0].children[0].children[0].heading).toBe("Grandchild");
    expect(sections[0].children[0].children[0].level).toBe(3);
    expect(sections[0].children[0].children[0].startLine).toBe(7);

    expect(sections[1].heading).toBe("Root2");
    expect(sections[1].level).toBe(1);
    expect(sections[1].startLine).toBe(10);
  });

  it("ignores headings inside fenced code blocks", () => {
    const md =
      "### Real Heading\n\ntext\n\n```\n### Not a heading\nsome code\n```\n\n#### Another real heading";
    const sections = parseSections(md);

    expect(sections.length).toBe(1);
    expect(sections[0].heading).toBe("Real Heading");
    expect(sections[0].level).toBe(3);
    expect(sections[0].children.length).toBe(1);
    expect(sections[0].children[0].heading).toBe("Another real heading");
    expect(sections[0].children[0].level).toBe(4);
  });

  it("handles empty input", () => {
    expect(parseSections("")).toEqual([]);
  });

  it("handles markdown with no headings", () => {
    const md = "Just some text\n\nMore text";
    expect(parseSections(md)).toEqual([]);
  });

  it("assigns correct endLine for sections", () => {
    const md = "# A\n\na\n## B\n\nb\n# C\n\nc";
    const sections = parseSections(md);

    expect(sections.length).toBe(2);
    expect(sections[0].heading).toBe("A");
    expect(sections[0].startLine).toBe(1);
    expect(sections[0].endLine).toBe(6);
    expect(sections[1].heading).toBe("C");
    expect(sections[1].startLine).toBe(7);
    expect(sections[1].endLine).toBe(9);
  });

  it("nests children correctly at multiple levels", () => {
    const md = "# L1\n## L2\n### L3\n#### L4";
    const sections = parseSections(md);

    expect(sections.length).toBe(1);
    expect(sections[0].heading).toBe("L1");
    expect(sections[0].children.length).toBe(1);
    expect(sections[0].children[0].heading).toBe("L2");
    expect(sections[0].children[0].children.length).toBe(1);
    expect(sections[0].children[0].children[0].heading).toBe("L3");
    expect(sections[0].children[0].children[0].children.length).toBe(1);
    expect(sections[0].children[0].children[0].children[0].heading).toBe("L4");
  });

  it("handles code fence with language tag", () => {
    const md =
      "# Title\n\n```javascript\n// This # is not a heading\nfunction() {}\n```\n\n## Sub";
    const sections = parseSections(md);

    expect(sections.length).toBe(1);
    expect(sections[0].children.length).toBe(1);
    expect(sections[0].children[0].heading).toBe("Sub");
  });
});
