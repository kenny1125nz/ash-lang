import { useEffect, useRef, useState } from "react";

export interface MenuItem {
  label: string;
  action?: () => void;
  disabled?: boolean;
  children?: MenuItem[];
}

interface TreeContextMenuProps {
  x: number;
  y: number;
  items: MenuItem[];
  onClose: () => void;
}

function MenuItemComponent({ item, onClose }: { item: MenuItem; onClose: () => void }) {
  const [subOpen, setSubOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!subOpen || !item.children) return;
    const handleClick = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setSubOpen(false);
      }
    };
    document.addEventListener("mousedown", handleClick);
    return () => document.removeEventListener("mousedown", handleClick);
  }, [subOpen, item.children]);

  if (item.children) {
    return (
      <div
        ref={ref}
        className="tree-context-menu-item tree-context-menu-item--parent"
        onMouseEnter={() => setSubOpen(true)}
        onMouseLeave={() => setSubOpen(false)}
      >
        <span className="tree-context-menu-label">{item.label}</span>
        <span className="tree-context-menu-arrow">▸</span>
        {subOpen && (
          <div className="tree-context-menu tree-context-menu--sub">
            {item.children.map((child, i) => (
              <MenuItemComponent key={i} item={child} onClose={onClose} />
            ))}
          </div>
        )}
      </div>
    );
  }

  return (
    <button
      className={`tree-context-menu-item${item.disabled ? " tree-context-menu-item--disabled" : ""}`}
      disabled={item.disabled}
      onClick={() => {
        if (!item.disabled && item.action) {
          item.action();
          onClose();
        }
      }}
    >
      {item.label}
    </button>
  );
}

export function TreeContextMenu({ x, y, items, onClose }: TreeContextMenuProps) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleClick = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("mousedown", handleClick);
    document.addEventListener("keydown", handleKey);
    return () => {
      document.removeEventListener("mousedown", handleClick);
      document.removeEventListener("keydown", handleKey);
    };
  }, [onClose]);

  return (
    <div
      className="tree-context-menu"
      ref={ref}
      style={{ left: x, top: y }}
    >
      {items.map((item, i) => (
        <MenuItemComponent key={i} item={item} onClose={onClose} />
      ))}
    </div>
  );
}
