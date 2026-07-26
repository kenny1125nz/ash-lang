import { useMemo, useState } from "react";
import { TreeNode } from "../types";

export interface ActorRow {
  name: string;
  path: string;
  setPath: string;
  treeIndexPath: number[];
  agent: string | null;
  model: string | null;
  assignedContainers: string[];
}

export type AssignmentMap = Record<string, string[]>;

interface ActorManagementPanelProps {
  actorsNode: TreeNode;
  onSelectActor: (path: number[]) => void;
  onBack: () => void;
  assignmentData: AssignmentMap | null;
  onAssignmentChange: (assignments: AssignmentMap) => void;
  projectPath: string;
}

const CONTAINERS = ["Goal", "Design", "Master-plan", "Action-plan", "Quality"];

function actorPath(setPath: string, fileName: string): string {
  const relative = setPath.replace(/^actors\/?/, "");
  return relative ? `actors/${relative}/${fileName}` : `actors/${fileName}`;
}

export function ActorManagementPanel({
  actorsNode, onSelectActor, onBack, assignmentData, onAssignmentChange, projectPath,
}: ActorManagementPanelProps) {
  const actors = useMemo(() => {
    const rows: ActorRow[] = [];
    function walk(node: TreeNode, setPath: string, indexPath: number[]) {
      if (!node.children) {
        if (!node.name.endsWith(".md")) return;
        const stem = node.name.replace(/^\d+-/, "").replace(/\.md$/, "");
        const path = actorPath(setPath, node.name);
        rows.push({
          name: stem,
          path,
          setPath,
          treeIndexPath: indexPath,
          agent: node.metadata?.agent ?? null,
          model: node.metadata?.model ?? null,
          assignedContainers: assignmentData?.[path] || [],
        });
        return;
      }
      for (let i = 0; i < node.children.length; i++) {
        const child = node.children[i];
        if (!child.children) {
          walk(child, setPath, [...indexPath, i]);
        } else {
          const childSet = setPath ? `${setPath}/${child.name}` : child.name;
          walk(child, childSet, [...indexPath, i]);
        }
      }
    }
    walk(actorsNode, "actors", []);
    rows.sort((a, b) => a.name.localeCompare(b.name));
    return rows;
  }, [actorsNode, assignmentData]);

  const [selectedActorPath, setSelectedActorPath] = useState<string | null>(null);
  const [showDropdown, setShowDropdown] = useState<string | null>(null);

  const handleToggleAssignment = (actorPath: string, container: string) => {
    const current = assignmentData?.[actorPath] || [];
    const next = current.includes(container)
      ? current.filter((c) => c !== container)
      : [...current, container];
    const newMap: AssignmentMap = { ...assignmentData, [actorPath]: next };
    onAssignmentChange(newMap);
  };

  if (selectedActorPath) {
    const actor = actors.find((a) => a.path === selectedActorPath);
    return (
      <div className="actor-panel">
        <button className="btn btn--small" onClick={() => setSelectedActorPath(null)}>← Back to actor list</button>
        <div className="actor-editor-placeholder">
          <p className="actor-path">{selectedActorPath}</p>
          <button
            className="btn btn--small btn--primary"
            onClick={() => actor && onSelectActor(actor.treeIndexPath)}
          >
            Open in viewer
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="actor-panel">
      <div className="actor-toolbar">
        <h3 className="actor-panel-title">Actors</h3>
        <div className="actor-toolbar-actions">
          <button className="btn btn--small btn--primary" onClick={() => console.log("add actor stub")}>Add actor</button>
          <button className="btn btn--small" disabled onClick={() => console.log("remove actor stub")}>Remove</button>
        </div>
      </div>

      <table className="actor-table">
        <thead>
          <tr>
            <th>Name</th>
            <th>Agent</th>
            <th>Model</th>
            <th>Assigned to</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {actors.map((actor) => (
            <tr key={actor.path} className="actor-row" onClick={() => setSelectedActorPath(actor.path)}>
              <td className="actor-name-cell">
                <span className="actor-name">{actor.name}</span>
                {actor.setPath !== "actors" && (
                  <span className="actor-set-label">{actor.setPath.replace(/^actors\//, "")}</span>
                )}
              </td>
              <td className="actor-agent-cell">{actor.agent || "—"}</td>
              <td className="actor-model-cell">{actor.model || "—"}</td>
              <td className="actor-assign-cell">
                {actor.assignedContainers.map((c) => (
                  <span key={c} className="actor-tag">{c}</span>
                ))}
              </td>
              <td>
                <button className="btn btn--small" onClick={(e) => { e.stopPropagation(); setShowDropdown(showDropdown === actor.path ? null : actor.path); }}>
                  Assign
                </button>
                {showDropdown === actor.path && (
                  <div className="assign-dropdown" onClick={(e) => e.stopPropagation()}>
                    {CONTAINERS.map((c) => (
                      <label key={c} className="assign-option">
                        <input
                          type="checkbox"
                          checked={actor.assignedContainers.includes(c)}
                          onChange={() => handleToggleAssignment(actor.path, c)}
                        />
                        {c}
                      </label>
                    ))}
                  </div>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
