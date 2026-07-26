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
      children: [],
    },
    {
      name: "Quality",
      children: [],
    },
    {
      name: "Actors",
      children: [],
    },
  ],
};
