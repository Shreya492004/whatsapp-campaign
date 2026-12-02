import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { useAction } from "../../../hooks/useAction";
import { contactsService, type ContactsSnapshot } from "../../../services/contactsService";
import type { CustomFieldType, Tag } from "../../../types/contacts";
import type { Actor } from "../../../types/team";
import type { ConfirmRequest } from "../../../components/common/ConfirmDialog";

interface TagsFieldsPanelProps {
  actor: Actor;
  data: ContactsSnapshot;
  canManage: boolean;
  onChanged: () => void;
  onConfirm: (request: ConfirmRequest) => void;
}

export function TagsFieldsPanel({ actor, data, canManage, onChanged, onConfirm }: TagsFieldsPanelProps) {
  const run = useAction();
  const [tagName, setTagName] = useState("");
  const [editing, setEditing] = useState<Tag | null>(null);
  const [fieldLabel, setFieldLabel] = useState("");
  const [fieldType, setFieldType] = useState<CustomFieldType>("text");
  const count = (id: string) => data.contacts.filter((c) => c.tagIds.includes(id)).length;
  const tagsFull = data.limits.tags !== null && data.tags.length >= data.limits.tags;
  const fieldsFull = data.limits.customFields !== null && data.customFields.length >= data.limits.customFields;

  async function saveTag(e: FormEvent) {
    e.preventDefault();
    if (await run(() => contactsService.saveTag(actor, tagName, editing?.id), editing ? "Tag renamed." : "Tag created.")) {
      setTagName("");
      setEditing(null);
      onChanged();
    }
  }

  async function addField(e: FormEvent) {
    e.preventDefault();
    if (await run(() => contactsService.createField(actor, fieldLabel, fieldType), "Custom field added.")) {
      setFieldLabel("");
      onChanged();
    }
  }

  return (
    <div className="grid-2">
      <section className="panel">
        <header className="panel-head">
          <div>
            <h3 className="panel-title">Tags</h3>
            <p className="muted-note">
              {data.tags.length} of {data.limits.tags ?? "unlimited"} used
            </p>
          </div>
        </header>
        <ul className="item-list">
          {data.tags.map((t) => (
            <li key={t.id}>
              <span>
                {t.name} <span className="muted-note">· {count(t.id)} contacts</span>
              </span>
              {canManage && (
                <span className="row">
                  <Button size="sm" variant="ghost" onClick={() => { setEditing(t); setTagName(t.name); }}>
                    Rename
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    className="btn-text-danger"
                    onClick={() =>
                      onConfirm({
                        title: `Delete tag "${t.name}"?`,
                        message: `It's removed from ${count(t.id)} contacts. Contacts are kept. A tag used by a list, sequence, routing rule, chatbot or pending campaign can't be deleted.`,
                        confirmLabel: "Delete tag",
                        destructive: true,
                        onConfirm: async () => {
                          if (await run(() => contactsService.deleteTag(actor, t.id), "Tag deleted.")) onChanged();
                        },
                      })
                    }
                  >
                    Delete
                  </Button>
                </span>
              )}
            </li>
          ))}
        </ul>
        {canManage && (
          <form className="inline-form" onSubmit={saveTag}>
            <label className="visually-hidden" htmlFor="tag-name">
              {editing ? "New tag name" : "Tag name"}
            </label>
            <input id="tag-name" className="field-input" placeholder={editing ? "New name" : "New tag name"} value={tagName} onChange={(e) => setTagName(e.target.value)} />
            <Button type="submit" variant="secondary" disabled={!editing && tagsFull}>
              {editing ? "Rename" : "Add tag"}
            </Button>
            {editing && (
              <Button variant="ghost" onClick={() => { setEditing(null); setTagName(""); }}>
                Cancel
              </Button>
            )}
          </form>
        )}
        {tagsFull && !editing && <p className="muted-note">Tag limit reached for the {data.planName} plan.</p>}
      </section>

      <section className="panel">
        <header className="panel-head">
          <div>
            <h3 className="panel-title">Custom fields</h3>
            <p className="muted-note">
              {data.customFields.length} of {data.limits.customFields ?? "unlimited"} used · usable as template variables
            </p>
          </div>
        </header>
        <ul className="item-list">
          {data.customFields.map((f) => (
            <li key={f.id}>
              <span>
                {f.label} <span className="muted-note mono">field.{f.key}</span> <span className="muted-note">· {f.type}</span>
              </span>
              {canManage && (
                <Button
                  size="sm"
                  variant="ghost"
                  className="btn-text-danger"
                  onClick={() =>
                    onConfirm({
                      title: `Delete field "${f.label}"?`,
                      message: "Values stored in this field on every contact will no longer be shown. A field used by a template, list, routing rule, chatbot or campaign can't be deleted.",
                      confirmLabel: "Delete field",
                      destructive: true,
                      onConfirm: async () => {
                        if (await run(() => contactsService.deleteField(actor, f.id), "Field deleted.")) onChanged();
                      },
                    })
                  }
                >
                  Delete
                </Button>
              )}
            </li>
          ))}
        </ul>
        {canManage && (
          <form className="inline-form" onSubmit={addField}>
            <label className="visually-hidden" htmlFor="field-label">
              Field name
            </label>
            <input id="field-label" className="field-input" placeholder="Field name, e.g. Order ID" value={fieldLabel} onChange={(e) => setFieldLabel(e.target.value)} />
            <label className="visually-hidden" htmlFor="field-type">
              Field type
            </label>
            <select id="field-type" className="field-select" value={fieldType} onChange={(e) => setFieldType(e.target.value as CustomFieldType)}>
              <option value="text">Text</option>
              <option value="number">Number</option>
              <option value="date">Date</option>
            </select>
            <Button type="submit" variant="secondary" disabled={fieldsFull}>
              Add field
            </Button>
          </form>
        )}
      </section>
    </div>
  );
}
