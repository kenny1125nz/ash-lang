import { TreeNode } from "./types";

export const MOCK_TREE: TreeNode = {
  name: "my-project",
  children: [
    {
      name: "Goal",
      children: [{ name: "01-vision.md" }],
    },
    {
      name: "Design",
      children: [
        { name: "01-ui-ux.md" },
        { name: "02-tech-decisions.md" },
      ],
    },
    {
      name: "Master-plan",
      children: [
        { name: "01-core.md" },
        { name: "02-operations.md" },
        { name: "03-quality-and-polish.md" },
      ],
    },
    {
      name: "Action-plan",
      children: [
        { name: "round-1", children: [{ name: "01-task.md" }] },
        { name: "round-2", children: [{ name: "01-task.md" }] },
      ],
    },
    {
      name: "Quality",
      children: [],
    },
    {
      name: "Actors",
      children: [
        {
          name: "action-plan",
          children: [
            { name: "implement.md" },
            { name: "oneshot-implement.md" },
            { name: "refine.md" },
            { name: "validate", children: [{ name: "01-check.md" }, { name: "02-report.md" }] },
          ],
        },
        {
          name: "master-plan",
          children: [
            { name: "scaffold.md" },
          ],
        },
        {
          name: "goal",
          children: [
            { name: "refine.md" },
          ],
        },
        {
          name: "common",
          children: [
            { name: "archive.md" },
          ],
        },
        { name: "export-notes.md" },
      ],
    },
  ],
};
