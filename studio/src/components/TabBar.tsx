import { Tab } from "../types";
import { labelFromPath } from "../path-utils";

interface TabBarProps {
  tabs: Tab[];
  activeTabId: string;
  onSwitchTab: (id: string) => void;
  onCloseTab: (id: string) => void;
  onNewProject: () => void;
  onToggleRightPanel: () => void;
}

export function TabBar({ tabs, activeTabId, onSwitchTab, onCloseTab, onNewProject, onToggleRightPanel }: TabBarProps) {
  return (
    <div className="tab-bar">
      <div className="tabs-container">
        {tabs.map((tab) => (
          <div
            key={tab.id}
            className={`tab ${tab.id === activeTabId ? "tab--active" : ""}`}
            onClick={() => onSwitchTab(tab.id)}
          >
            <span className="tab-label">{tab.treeRoot?.name || labelFromPath(tab.projectPath)}</span>
            <button
              className="tab-close"
              onClick={(e) => {
                e.stopPropagation();
                onCloseTab(tab.id);
              }}
              title="Close tab"
            >
              ×
            </button>
          </div>
        ))}
      </div>
      <button className="tab-new" onClick={onNewProject} title="Open project">
        +
      </button>
      <button className="tab-right-toggle" onClick={onToggleRightPanel} title="Toggle right panel">
        ☰
      </button>
    </div>
  );
}
