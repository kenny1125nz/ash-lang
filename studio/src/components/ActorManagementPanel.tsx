import { useMemo, useState, useEffect, useRef, useCallback } from "react";
import { TreeNode } from "../types";
import { toDirName } from "../path-utils";

export interface ActorRow {
  name: string;
  path: string;
  setPath: string;
  treePath: string;
  agent: string | null;
  model: string | null;
  assignedContainers: string[];
  temp?: boolean;
}

export type AssignmentMap = Record<string, string[]>;

interface ActorManagementPanelProps {
  actorsNode: TreeNode;
  onSelectActor: (path: string) => void;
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

function collectSetPaths(node: TreeNode): string[] {
  if (!node.children) return [];
  const paths: string[] = [];
  for (const child of node.children) {
    if (!child.children) continue;
    paths.push(child.name);
    for (const sub of child.children) {
      if (sub.children) {
        paths.push(`${child.name}/${sub.name}`);
      }
    }
  }
  return paths;
}

export function ActorManagementPanel({
  actorsNode, onSelectActor, onBack, assignmentData, onAssignmentChange, projectPath,
}: ActorManagementPanelProps) {
  const [showDropdown, setShowDropdown] = useState<string | null>(null);
  const [showForm, setShowForm] = useState(false);
  const [formName, setFormName] = useState("");
  const [formSetPath, setFormSetPath] = useState("");
  const [formAgent, setFormAgent] = useState("");
  const [formModel, setFormModel] = useState("");
  const [tempRows, setTempRows] = useState<ActorRow[]>([]);
  const dropdownRef = useRef<HTMLDivElement>(null);

  const actors = useMemo(() => {
    const rows: ActorRow[] = [];
    function walk(node: TreeNode, setPath: string, treePath: string) {
      if (!node.children) {
        if (!node.name.endsWith(".md")) return;
        const stem = node.name.replace(/^\d+-/, "").replace(/\.md$/, "");
        rows.push({
          name: stem,
          path: actorPath(setPath, node.name),
          setPath,
          treePath,
          agent: node.metadata?.agent ?? null,
          model: node.metadata?.model ?? null,
          assignedContainers: assignmentData?.[actorPath(setPath, node.name)] || [],
        });
        return;
      }
      for (const child of node.children) {
        const childTreePath = treePath ? `${treePath}/${toDirName(child.name)}` : toDirName(child.name);
        if (!child.children) {
          walk(child, setPath, childTreePath);
        } else {
          const childSet = setPath ? `${setPath}/${child.name}` : child.name;
          walk(child, childSet, childTreePath);
        }
      }
    }
    walk(actorsNode, "actors", "");
    rows.sort((a, b) => a.name.localeCompare(b.name));
    return rows;
  }, [actorsNode, assignmentData]);

  const allRows = useMemo(() => {
    const combined = [...actors, ...tempRows];
    combined.sort((a, b) => a.name.localeCompare(b.name));
    return combined;
  }, [actors, tempRows]);

  const setPaths = useMemo(() => collectSetPaths(actorsNode), [actorsNode]);

  useEffect(() => {
    if (!showDropdown) return;
    function handleClick(e: MouseEvent) {
      if (dropdownRef.current && !dropdownRef.current.contains(e.target as Node)) {
        setShowDropdown(null);
      }
    }
    document.addEventListener("mousedown", handleClick);
    return () => document.removeEventListener("mousedown", handleClick);
  }, [showDropdown]);

  const handleToggleAssignment = (actorPath: string, container: string) => {
    const current = assignmentData?.[actorPath] || [];
    const next = [...current];
    const idx = next.indexOf(container);
    if (idx >= 0) {
      next.splice(idx, 1);
    } else {
      next.push(container);
    }
    const newMap: AssignmentMap = { ...assignmentData, [actorPath]: next };
    onAssignmentChange(newMap);
  };

  const handleAddActor = () => {
    if (!formName.trim()) return;
    const stem = formName.trim();
    const fileName = `01-${stem}.md`;
    const filePath = formSetPath ? `actors/${formSetPath}/${fileName}` : `actors/${fileName}`;
    const rowSetPath = formSetPath ? `actors/${formSetPath}` : "actors";
    const row: ActorRow = {
      name: stem,
      path: filePath,
      setPath: rowSetPath,
      treePath: "",
      agent: formAgent || null,
      model: formModel || null,
      assignedContainers: [],
      temp: true,
    };
    setTempRows((prev) => [...prev, row]);
    console.log("add actor stub", { name: stem, setPath: formSetPath, agent: formAgent || undefined, model: formModel || undefined });
    setFormName("");
    setFormAgent("");
    setFormModel("");
    setShowForm(false);
  };

  const handleRemoveTempRow = (path: string) => {
    setTempRows((prev) => prev.filter((r) => r.path !== path));
  };

  return (
    <div className="actor-panel">
      <div className="actor-toolbar">
        <h3 className="actor-panel-title">Actors</h3>
        <div className="actor-toolbar-actions">
          <button className="btn btn--small btn--primary" onClick={() => setShowForm(!showForm)}>
            {showForm ? "Cancel" : "Add actor"}
          </button>
          <button
            className="btn btn--small"
            disabled={tempRows.length === 0}
            onClick={() => tempRows.length > 0 && handleRemoveTempRow(tempRows[tempRows.length - 1].path)}
          >
            Remove
          </button>
        </div>
      </div>

      {!assignmentData && (
        <div className="actor-warning">Assignments not loaded — changes will not persist across sessions.</div>
      )}

      {showForm && (
        <div className="actor-form">
          <input
            type="text"
            placeholder="Actor name"
            value={formName}
            onChange={(e) => setFormName(e.target.value)}
            className="actor-form-input"
          />
          <select
            value={formSetPath}
            onChange={(e) => setFormSetPath(e.target.value)}
            className="actor-form-input"
          >
            <option value="">(root set)</option>
            {setPaths.map((sp) => (
              <option key={sp} value={sp}>{sp}</option>
            ))}
          </select>
          <input
            type="text"
            placeholder="Agent (optional)"
            value={formAgent}
            onChange={(e) => setFormAgent(e.target.value)}
            className="actor-form-input"
          />
          <input
            type="text"
            placeholder="Model (optional)"
            value={formModel}
            onChange={(e) => setFormModel(e.target.value)}
            className="actor-form-input"
          />
          <button className="btn btn--small btn--primary" onClick={handleAddActor}>Create</button>
        </div>
      )}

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
          {allRows.map((actor) => (
            <tr
              key={`${actor.path}${actor.temp ? "--temp" : ""}`}
              className={`actor-row${actor.temp ? " actor-row--temp" : ""}`}
              onClick={() => !actor.temp && onSelectActor(actor.treePath)}
            >
              <td className="actor-name-cell">
                <span className="actor-name">
                  {actor.name}
                  {actor.temp && <span className="actor-unsaved"> (unsaved)</span>}
                </span>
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
                {actor.temp ? (
                  <button className="btn btn--small" onClick={(e) => { e.stopPropagation(); handleRemoveTempRow(actor.path); }}>✕</button>
                ) : (
                  <>
                    <button className="btn btn--small" onClick={(e) => { e.stopPropagation(); setShowDropdown(showDropdown === actor.path ? null : actor.path); }}>
                      Assign
                    </button>
                    {showDropdown === actor.path && (
                      <div className="assign-dropdown" ref={dropdownRef} onClick={(e) => e.stopPropagation()}>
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
                  </>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
