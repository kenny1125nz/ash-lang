import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, act } from "@testing-library/react";
import { RightPanel, HistoryEntry, ProcessEntry } from "../components/RightPanel";
import { AppShell } from "../components/AppShell";
import { store } from "../store/store";
import { MOCK_TREE } from "../mock";

const MOCK_HISTORY: HistoryEntry[] = [
  {
    id: "h1",
    instruction: "Refine the introduction paragraph",
    filePath: "goal/01-vision.md",
    actor: "refine",
    timestamp: "2026-07-29T10:00:00Z",
    outcome: "passed",
    duration: 3200,
    steps: [
      { name: "analyze", status: "passed", duration: 1500 },
      { name: "write", status: "passed", duration: 1700 },
    ],
  },
  {
    id: "h2",
    instruction: "Fix the typo in section 3",
    filePath: "design/01-ui-ux.md",
    timestamp: "2026-07-29T10:05:00Z",
    outcome: "failed",
    duration: 1500,
  },
  {
    id: "h3",
    instruction: "Add new observation about performance",
    filePath: "observations/",
    actor: "archive",
    timestamp: "2026-07-29T10:10:00Z",
    outcome: "running",
  },
];

const MOCK_PROCESSES: ProcessEntry[] = [
  {
    id: "p1",
    taskId: "task-001",
    status: "running",
    targetFile: "action-plan/round-2/01-task.md",
    targetActor: "implement",
  },
  {
    id: "p2",
    taskId: "task-002",
    status: "paused",
    targetActor: "validate",
  },
];

describe("RightPanel", () => {
  it("renders nothing when collapsed", () => {
    const { container } = render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={MOCK_PROCESSES}
        collapsed={true}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    expect(container.innerHTML).toBe("");
  });

  it("renders history tab content by default", () => {
    render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={MOCK_PROCESSES}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    expect(screen.getByText("Refine the introduction paragraph")).toBeInTheDocument();
    expect(screen.getByText("Fix the typo in section 3")).toBeInTheDocument();
    expect(screen.getByText("Add new observation about performance")).toBeInTheDocument();
  });

  it("renders 3 history entries in order", () => {
    const { container } = render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={MOCK_PROCESSES}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    const entries = container.querySelectorAll("[data-testid^='history-entry-']");
    expect(entries.length).toBe(3);
    expect(entries[0].getAttribute("data-testid")).toBe("history-entry-h1");
    expect(entries[1].getAttribute("data-testid")).toBe("history-entry-h2");
    expect(entries[2].getAttribute("data-testid")).toBe("history-entry-h3");
  });

  it("shows empty state when no history", () => {
    render(
      <RightPanel
        history={[]}
        processes={MOCK_PROCESSES}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    expect(screen.getByText("No history yet")).toBeInTheDocument();
  });

  it("shows empty state when no processes", () => {
    render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={[]}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    fireEvent.click(screen.getByText("Processes"));
    expect(screen.getByText("No running processes")).toBeInTheDocument();
  });

  it("switches to processes tab and shows process entries", () => {
    render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={MOCK_PROCESSES}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    fireEvent.click(screen.getByText(/Processes/));
    expect(screen.getByText("task-001")).toBeInTheDocument();
    expect(screen.getByText("task-002")).toBeInTheDocument();
  });

  it("inspect button calls onInspect with task id", () => {
    const onInspect = vi.fn();
    render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={MOCK_PROCESSES}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={onInspect}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    fireEvent.click(screen.getByText(/Processes/));
    const inspectButtons = screen.getAllByText("Inspect");
    fireEvent.click(inspectButtons[0]);
    expect(onInspect).toHaveBeenCalledWith("task-001");
  });

  it("pause button calls onPause with task id for running process", () => {
    const onPause = vi.fn();
    render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={MOCK_PROCESSES}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={onPause}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    fireEvent.click(screen.getByText(/Processes/));
    const pauseButtons = screen.getAllByText("Pause");
    fireEvent.click(pauseButtons[0]);
    expect(onPause).toHaveBeenCalledWith("task-001");
  });

  it("resume button calls onResume with task id for paused process", () => {
    const onResume = vi.fn();
    render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={MOCK_PROCESSES}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={onResume}
        onTerminate={() => {}}
      />
    );
    fireEvent.click(screen.getByText(/Processes/));
    const resumeButtons = screen.getAllByText("Resume");
    fireEvent.click(resumeButtons[0]);
    expect(onResume).toHaveBeenCalledWith("task-002");
  });

  it("terminate button calls onTerminate with task id", () => {
    const onTerminate = vi.fn();
    render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={MOCK_PROCESSES}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={onTerminate}
      />
    );
    fireEvent.click(screen.getByText(/Processes/));
    const terminateButtons = screen.getAllByText("Terminate");
    fireEvent.click(terminateButtons[0]);
    expect(onTerminate).toHaveBeenCalledWith("task-001");
  });

  it("renders outcome icons for passed, failed, running", () => {
    const { container } = render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={[]}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    const outcomes = container.querySelectorAll(".right-history-outcome");
    expect(outcomes.length).toBe(3);
  });

  it("calls onToggleCollapse when close button clicked", () => {
    const onToggle = vi.fn();
    render(
      <RightPanel
        history={[]}
        processes={[]}
        collapsed={false}
        onToggleCollapse={onToggle}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    fireEvent.click(screen.getByTitle("Close panel"));
    expect(onToggle).toHaveBeenCalledTimes(1);
  });

  it("shows process count badge in tab", () => {
    render(
      <RightPanel
        history={[]}
        processes={MOCK_PROCESSES}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    expect(screen.getByText("Processes (2)")).toBeInTheDocument();
  });

  it("shows pipeline steps when history entry is expanded", () => {
    render(
      <RightPanel
        history={MOCK_HISTORY}
        processes={[]}
        collapsed={false}
        onToggleCollapse={() => {}}
        onInspect={() => {}}
        onPause={() => {}}
        onResume={() => {}}
        onTerminate={() => {}}
      />
    );
    const header = screen.getByText("Refine the introduction paragraph");
    fireEvent.click(header);
    expect(screen.getByText("analyze")).toBeInTheDocument();
    expect(screen.getByText("write")).toBeInTheDocument();
  });
});

describe("RightPanel integration in AppShell", () => {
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

  it("toggle button opens and closes the right panel", async () => {
    const id = store.addTab("/test/p", MOCK_TREE);
    store.switchTab(id);
    render(<AppShell />);
    await act(async () => { await new Promise((r) => setTimeout(r, 0)); });

    // Panel starts collapsed — "History" text should not be visible
    expect(screen.queryByText("History")).not.toBeInTheDocument();

    // Click the toggle button
    fireEvent.click(screen.getByTitle("Toggle right panel"));

    // Panel should now be visible
    expect(screen.getByText("History")).toBeInTheDocument();

    // Click close button inside the panel
    fireEvent.click(screen.getByTitle("Close panel"));

    // Panel should be hidden again
    expect(screen.queryByText("History")).not.toBeInTheDocument();
  });
});
