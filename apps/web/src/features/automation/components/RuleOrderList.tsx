import { useState } from "react";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { WORKFLOW_TYPES } from "../../../config/automation";
import type { Workflow } from "../../../types/automation";

interface RuleOrderListProps {
  workflows: Workflow[];
  onCancel: () => void;
  onSave: (ids: string[]) => Promise<void>;
}

/** Drag rules (or use the arrow buttons) to set the order they are checked in. */
export function RuleOrderList({ workflows, onCancel, onSave }: RuleOrderListProps) {
  const [order, setOrder] = useState(workflows);
  const [dragging, setDragging] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const changed = order.some((w, i) => w.id !== workflows[i]?.id);

  function move(from: number, to: number) {
    if (to < 0 || to >= order.length || from === to) return;
    const next = [...order];
    const [item] = next.splice(from, 1);
    next.splice(to, 0, item);
    setOrder(next);
  }

  return (
    <div className="stack">
      <p className="muted-note">Rules are checked from top to bottom. When two rules match the same message, only the higher one runs. Drag a rule or use the arrows.</p>
      <ol className="rule-order" aria-label="Rule order">
        {order.map((w, i) => (
          <li
            key={w.id}
            draggable
            className={`rule-order-item${dragging === w.id ? " is-dragging" : ""}`}
            onDragStart={(e) => {
              setDragging(w.id);
              e.dataTransfer.effectAllowed = "move";
            }}
            onDragEnd={() => setDragging(null)}
            onDragOver={(e) => {
              e.preventDefault();
              if (!dragging || dragging === w.id) return;
              move(order.findIndex((x) => x.id === dragging), i);
            }}
          >
            <span className="rule-handle" aria-hidden="true">
              ⋮⋮
            </span>
            <span className="rule-position">{i + 1}</span>
            <span className="rule-copy">
              <span className="member-name">{w.name}</span>
              <span className="muted-note">{WORKFLOW_TYPES[w.type].trigger}</span>
            </span>
            {!w.enabled && <Badge>Off</Badge>}
            <span className="row">
              <Button size="sm" variant="ghost" aria-label={`Move ${w.name} up`} disabled={i === 0} onClick={() => move(i, i - 1)}>
                ↑
              </Button>
              <Button size="sm" variant="ghost" aria-label={`Move ${w.name} down`} disabled={i === order.length - 1} onClick={() => move(i, i + 1)}>
                ↓
              </Button>
            </span>
          </li>
        ))}
      </ol>
      <div className="row">
        <Button variant="secondary" onClick={onCancel}>
          Cancel
        </Button>
        <Button
          variant="primary"
          loading={saving}
          disabled={!changed}
          onClick={async () => {
            setSaving(true);
            try {
              await onSave(order.map((w) => w.id));
            } finally {
              setSaving(false);
            }
          }}
        >
          Save order
        </Button>
      </div>
    </div>
  );
}
