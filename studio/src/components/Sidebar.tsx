export type SidebarTab = "planning" | "execution" | "actors";

interface SidebarTabConfig {
  id: SidebarTab;
  icon: string;
  label: string;
  containers: string[];
}

export const SIDEBAR_TABS: SidebarTabConfig[] = [
  { id: "planning", icon: "📋", label: "Planning", containers: ["observations", "goal", "design", "master-plan"] },
  { id: "execution", icon: "▶", label: "Execution", containers: ["action-plan"] },
  { id: "actors", icon: "👤", label: "Actors", containers: ["actors"] },
];

interface SidebarProps {
  activeTab: SidebarTab;
  onTabChange: (tab: SidebarTab) => void;
  runningTabs: Set<SidebarTab>;
}

export function Sidebar({ activeTab, onTabChange, runningTabs }: SidebarProps) {
  return (
    <div className="sidebar">
      {SIDEBAR_TABS.map((tab) => {
        const isActive = activeTab === tab.id;
        const isGlowing = runningTabs.has(tab.id);
        const cls = [
          "sidebar-btn",
          isActive ? "sidebar-btn--active" : "",
          isGlowing ? "sidebar-btn--glow" : "",
        ].filter(Boolean).join(" ");
        return (
          <button
            key={tab.id}
            className={cls}
            onClick={() => onTabChange(tab.id)}
            title={tab.label}
          >
            <span className="sidebar-btn-icon">{tab.icon}</span>
          </button>
        );
      })}
    </div>
  );
}

export function getContainersForTab(tab: SidebarTab): string[] {
  const found = SIDEBAR_TABS.find((t) => t.id === tab);
  if (!found) throw new Error(`Unknown sidebar tab: ${tab}`);
  return found.containers;
}
