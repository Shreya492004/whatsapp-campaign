import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { Checkbox, SelectField, Switch, TextAreaField } from "../../../components/common/Fields";
import { errorMessage } from "../../../hooks/useAction";
import { useToast } from "../../../components/common/Toast";
import type { DefaultAction } from "../../../types/automation";

const WAIT_OPTIONS = [5, 10, 15, 30, 60, 120];

interface DefaultActionPanelProps {
  value: DefaultAction;
  canManage: boolean;
  onSave: (value: DefaultAction) => Promise<void>;
}

/** The fallback reply when no rule or keyword matched and no agent answered in time. */
export function DefaultActionPanel({ value, canManage, onSave }: DefaultActionPanelProps) {
  const toast = useToast();
  const [form, setForm] = useState(value);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const changed = JSON.stringify(form) !== JSON.stringify(value);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave(form);
      toast(form.enabled ? "Default action saved." : "Default action turned off.");
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="panel form default-action" onSubmit={submit} noValidate>
      <div className="panel-bar">
        <div>
          <h2 className="panel-title">Default action</h2>
          <p className="muted-note">Sent only when no rule or keyword action replied and no agent has answered within the wait time. It makes sure no customer is left without a response.</p>
        </div>
        <span className="inline-switch">
          <Switch label="Default action on" checked={form.enabled} disabled={!canManage} onChange={(enabled) => setForm({ ...form, enabled })} />
          <span className="muted-note">{form.enabled ? "On" : "Off"}</span>
        </span>
      </div>
      <fieldset className="fieldset" disabled={!canManage || !form.enabled}>
        <TextAreaField label="Fallback message" rows={4} maxLength={4096} value={form.message} onChange={(e) => setForm({ ...form, message: e.target.value })} />
        <div className="form-grid">
          <SelectField
            label="Wait for an agent reply for"
            value={String(form.waitMinutes)}
            onChange={(e) => setForm({ ...form, waitMinutes: Number(e.target.value) })}
            options={WAIT_OPTIONS.map((m) => ({ value: String(m), label: m < 60 ? `${m} minutes` : `${m / 60} hour${m > 60 ? "s" : ""}` }))}
          />
          <Checkbox
            label="At most once a day per conversation"
            description="Prevents repeating the same message to a customer who keeps writing."
            checked={form.oncePerDay}
            onChange={(oncePerDay) => setForm({ ...form, oncePerDay })}
          />
        </div>
      </fieldset>
      <p className="muted-note">Like other automatic replies, it's only sent inside the 24-hour customer service window and never to opted-out contacts.</p>
      {error && <p className="alert alert-danger">{error}</p>}
      {canManage && (
        <div className="row">
          <Button type="button" variant="secondary" disabled={!changed} onClick={() => setForm(value)}>
            Discard changes
          </Button>
          <Button type="submit" variant="primary" loading={saving} disabled={!changed}>
            Save
          </Button>
        </div>
      )}
    </form>
  );
}
