import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, act } from "@testing-library/react";
import { NewArtifactModal } from "../components/NewArtifactModal";
import { AppShell } from "../components/AppShell";
import { store } from "../store/store";
import { MOCK_TREE } from "../mock";

describe("NewArtifactModal", () => {
  it("renders with given artifact type and container", () => {
    const { container } = render(
      <NewArtifactModal
        artifactType="Goal"
        container="goal"
        onClose={() => {}}
        onSubmit={() => Promise.resolve()}
      />
    );
    expect(screen.getByText("New Goal")).toBeInTheDocument();
    expect(container.querySelector("code")?.textContent).toBe("goal");
  });

  it("submit button disabled when description empty", () => {
    render(
      <NewArtifactModal
        artifactType="Design"
        container="design"
        onClose={() => {}}
        onSubmit={() => Promise.resolve()}
      />
    );
    expect(screen.getByText("Create")).toBeDisabled();
  });

  it("submit enabled after typing description", () => {
    render(
      <NewArtifactModal
        artifactType="Plan"
        container="master-plan"
        onClose={() => {}}
        onSubmit={() => Promise.resolve()}
      />
    );
    const textarea = screen.getByPlaceholderText("Describe the content, scope, and structure...");
    fireEvent.change(textarea, { target: { value: "Create a new plan" } });
    expect(screen.getByText("Create")).not.toBeDisabled();
  });

  it("calls onSubmit with description and closes on success", async () => {
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    const onClose = vi.fn();
    render(
      <NewArtifactModal
        artifactType="Goal"
        container="goal"
        onClose={onClose}
        onSubmit={onSubmit}
      />
    );
    const textarea = screen.getByPlaceholderText("Describe the content, scope, and structure...");
    fireEvent.change(textarea, { target: { value: "A new goal" } });
    await act(async () => {
      fireEvent.click(screen.getByText("Create"));
    });
    expect(onSubmit).toHaveBeenCalledWith("A new goal");
    expect(onClose).toHaveBeenCalled();
  });

  it("shows error when onSubmit rejects", async () => {
    const onSubmit = vi.fn().mockRejectedValue(new Error("Server error"));
    render(
      <NewArtifactModal
        artifactType="Design"
        container="design"
        onClose={() => {}}
        onSubmit={onSubmit}
      />
    );
    const textarea = screen.getByPlaceholderText("Describe the content, scope, and structure...");
    fireEvent.change(textarea, { target: { value: "A new design" } });
    await act(async () => {
      fireEvent.click(screen.getByText("Create"));
    });
    expect(screen.getByText("Server error")).toBeInTheDocument();
  });

  it("calls onClose when Escape pressed", () => {
    const onClose = vi.fn();
    render(
      <NewArtifactModal
        artifactType="Actor"
        container="actors"
        onClose={onClose}
        onSubmit={() => Promise.resolve()}
      />
    );
    fireEvent.keyDown(screen.getByRole("textbox"), { key: "Escape" });
    expect(onClose).toHaveBeenCalled();
  });

  it("calls onClose when backdrop clicked", () => {
    const onClose = vi.fn();
    const { container } = render(
      <NewArtifactModal
        artifactType="Observation"
        container="observations"
        onClose={onClose}
        onSubmit={() => Promise.resolve()}
      />
    );
    fireEvent.click(container.querySelector(".overlay-backdrop")!);
    expect(onClose).toHaveBeenCalled();
  });
});

describe("NewArtifact flow integration in AppShell", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    const state = store.getState();
    for (const tab of [...state.tabs]) {
      store.removeTab(tab.id);
    }
    store.clearContentCache();
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(
      new Response(JSON.stringify({}), { status: 200 })
    ));
  });

  const expandRoot = (id: string) => {
    const s = new Set<string>();
    s.add("");
    store.setExpandedPaths(id, s);
  };

  it("right-clicking a container shows New sub-menu", () => {
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "goal/01-vision.md");
    expandRoot(id);
    render(<AppShell />);
    act(() => { new Promise((r) => setTimeout(r, 0)); });

    fireEvent.contextMenu(screen.getAllByText("Goal")[0]);
    expect(screen.getByText("New")).toBeInTheDocument();
  });

  it("right-clicking project root shows New sub-menu", () => {
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "goal/01-vision.md");
    expandRoot(id);
    const { container } = render(<AppShell />);
    act(() => { new Promise((r) => setTimeout(r, 0)); });

    // Root node is the first .tree-label in the tree
    const rootLabel = container.querySelector(".tree-panel .tree-label");
    if (rootLabel) fireEvent.contextMenu(rootLabel);
    expect(screen.getByText("New")).toBeInTheDocument();
  });

  it("right-clicking a file leaf does not show New sub-menu", () => {
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    // Expand paths so 01-vision.md (under Goal) is visible
    const s = new Set<string>();
    s.add("");
    s.add("goal");
    store.setExpandedPaths(id, s);
    store.setActiveSelection(id, "goal/01-vision.md");
    render(<AppShell />);
    act(() => { new Promise((r) => setTimeout(r, 0)); });

    fireEvent.contextMenu(screen.getByText("01-vision.md"));
    expect(screen.queryByText("New")).not.toBeInTheDocument();
  });

  it("New sub-menu shows all 5 artifact types", () => {
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "goal/01-vision.md");
    expandRoot(id);
    render(<AppShell />);
    act(() => { new Promise((r) => setTimeout(r, 0)); });

    fireEvent.contextMenu(screen.getAllByText("Goal")[0]);
    fireEvent.mouseEnter(screen.getByText("New"));
    const getAllInMenu = (text: string) =>
      screen.getAllByText(text).filter((el) => el.closest(".tree-context-menu"));
    expect(getAllInMenu("Goal").length).toBeGreaterThanOrEqual(1);
    expect(getAllInMenu("Design").length).toBeGreaterThanOrEqual(1);
    expect(getAllInMenu("Plan").length).toBeGreaterThanOrEqual(1);
    expect(getAllInMenu("Actor").length).toBeGreaterThanOrEqual(1);
    expect(getAllInMenu("Observation").length).toBeGreaterThanOrEqual(1);
  });

  it("selecting Goal from New sub-menu opens modal with correct container", () => {
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "goal/01-vision.md");
    expandRoot(id);
    render(<AppShell />);
    act(() => { new Promise((r) => setTimeout(r, 0)); });

    fireEvent.contextMenu(screen.getAllByText("Goal")[0]);
    fireEvent.mouseEnter(screen.getByText("New"));
    fireEvent.click(screen.getAllByText("Goal").filter(
      (el) => el.closest(".tree-context-menu")
    )[0]);
    expect(screen.getByText("New Goal")).toBeInTheDocument();
  });

  it("submitting modal dispatches POST /instruct with instruction payload", async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      new Response(JSON.stringify({}), { status: 200 })
    );
    vi.stubGlobal("fetch", fetchMock);
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "goal/01-vision.md");
    expandRoot(id);
    render(<AppShell />);
    await act(async () => { await new Promise((r) => setTimeout(r, 0)); });

    // Open New → Goal modal
    fireEvent.contextMenu(screen.getAllByText("Goal")[0]);
    fireEvent.mouseEnter(screen.getByText("New"));
    fireEvent.click(screen.getAllByText("Goal").filter(
      (el) => el.closest(".tree-context-menu")
    )[0]);

    // Fill and submit
    const textarea = screen.getByPlaceholderText("Describe the content, scope, and structure...");
    fireEvent.change(textarea, { target: { value: "A new vision document" } });
    await act(async () => {
      fireEvent.click(screen.getByText("Create"));
    });
    await act(async () => { await new Promise((r) => setTimeout(r, 0)); });

    const instructCalls = fetchMock.mock.calls.filter(
      (call: unknown[]) => typeof call[0] === "string" && (call[0] as string).includes("/instruct")
    );
    expect(instructCalls.length).toBe(1);
    const body = JSON.parse((instructCalls[0][1] as any).body);
    expect(body.path).toBe("goal");
    expect(body.instruction).toContain("Goal");
    expect(body.instruction).toContain("A new vision document");
  });

  it("creates Design artifact under design/ with correct prefix context", async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      new Response(JSON.stringify({}), { status: 200 })
    );
    vi.stubGlobal("fetch", fetchMock);
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    store.setActiveSelection(id, "goal/01-vision.md");
    const s = new Set<string>();
    s.add("");
    store.setExpandedPaths(id, s);
    render(<AppShell />);
    await act(async () => { await new Promise((r) => setTimeout(r, 0)); });

    // Right-click Design container → New → Design
    fireEvent.contextMenu(screen.getAllByText("Design")[0]);
    fireEvent.mouseEnter(screen.getByText("New"));
    fireEvent.click(screen.getAllByText("Design").filter(
      (el) => el.closest(".tree-context-menu")
    )[0]);

    const textarea = screen.getByPlaceholderText("Describe the content, scope, and structure...");
    fireEvent.change(textarea, { target: { value: "A new design document" } });
    await act(async () => {
      fireEvent.click(screen.getByText("Create"));
    });
    await act(async () => { await new Promise((r) => setTimeout(r, 0)); });

    const instructCalls = fetchMock.mock.calls.filter(
      (call: unknown[]) => typeof call[0] === "string" && (call[0] as string).includes("/instruct")
    );
    expect(instructCalls.length).toBe(1);
    const body = JSON.parse((instructCalls[0][1] as any).body);
    expect(body.path).toBe("design");
    expect(body.instruction).toContain("Design");
    // design/ has 2 files (01-ui-ux.md, 02-tech-decisions.md) → prefix should be 03
    expect(body.instruction).toContain("03-");
    expect(body.instruction).toContain("01-ui-ux.md");
    expect(body.instruction).toContain("02-tech-decisions.md");
  });
});
