import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { SelectField, TextAreaField, TextField } from "../../../components/common/Fields";
import { Modal } from "../../../components/common/Modal";
import { WORKFLOW_TYPES } from "../../../config/automation";
import { errorMessage } from "../../../hooks/useAction";
import { chatbotService } from "../../../services/chatbotService";
import type { Workflow, WorkflowType } from "../../../types/automation";
import type { Member } from "../../../types/team";

interface WorkflowFormModalProps {
  open: boolean;
  workflow: Workflow | null;
  agents: Member[];
  onClose: () => void;
  onSave: (input: { name: string; type: WorkflowType; config: Record<string, string> }) => Promise<void>;
}

export function WorkflowFormModal(props: WorkflowFormModalProps) {
  return (
    <Modal open={props.open} title={props.workflow ? `Edit ${props.workflow.name}` : "New workflow"} description="Simple trigger → action rules. Opted-out contacts are always skipped." onClose={props.onClose} variant="wide">
      <WorkflowForm {...props} />
    </Modal>
  );
}

function WorkflowForm({ workflow, agents, onClose, onSave }: WorkflowFormModalProps) {
  const [type, setType] = useState<WorkflowType>(workflow?.type ?? "welcome");
  const [name, setName] = useState(workflow?.name ?? WORKFLOW_TYPES.welcome.label);
  const [config, setConfig] = useState<Record<string, string>>(workflow?.config ?? {});
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const info = WORKFLOW_TYPES[type];

  function changeType(next: WorkflowType) {
    setType(next);
    setConfig(Object.fromEntries(WORKFLOW_TYPES[next].fields.filter((f) => f.options).map((f) => [f.key, f.options![0].value])));
    if (!workflow) setName(WORKFLOW_TYPES[next].label);
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave({ name, type, config });
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="form" onSubmit={submit} noValidate>
      {!workflow && (
        <fieldset className="fieldset">
          <legend className="field-label">What should happen?</legend>
          <div className="type-grid">
            {(Object.keys(WORKFLOW_TYPES) as WorkflowType[]).map((t) => (
              <label key={t} className="role-option">
                <input type="radio" name="wf-type" checked={type === t} onChange={() => changeType(t)} />
                <span>
                  <span className="role-option-title">{WORKFLOW_TYPES[t].label}</span>
                  <span className="role-option-description">{WORKFLOW_TYPES[t].description}</span>
                </span>
              </label>
            ))}
          </div>
        </fieldset>
      )}
      <p className="trigger-line">
        <strong>When:</strong> {info.trigger}
      </p>
      <TextField label="Workflow name" value={name} onChange={(e) => setName(e.target.value)} />
      <div className="form-grid">
        {info.fields.map((f) => {
          const value = config[f.key] ?? "";
          const onChange = (v: string) => setConfig({ ...config, [f.key]: v });
          if (f.kind === "textarea") return <TextAreaField key={f.key} label={f.label} hint={f.hint} rows={3} value={value} onChange={(e) => onChange(e.target.value)} className="span-2" />;
          if (f.kind === "select") return <SelectField key={f.key} label={f.label} hint={f.hint} value={value} onChange={(e) => onChange(e.target.value)} options={f.options ?? []} />;
          if (f.kind === "chatbot")
            return (
              <SelectField
                key={f.key}
                label={f.label}
                hint={f.hint}
                value={value}
                onChange={(e) => onChange(e.target.value)}
                options={[{ value: "", label: "No chatbot" }, ...chatbotService.listNow().map((b) => ({ value: b.id, label: b.enabled ? b.name : `${b.name} (off)` }))]}
              />
            );
          if (f.kind === "agent")
            return (
              <SelectField
                key={f.key}
                label={f.label}
                hint={f.hint}
                value={value}
                disabled={config.strategy !== "specific"}
                onChange={(e) => onChange(e.target.value)}
                options={[{ value: "", label: "Choose an agent" }, ...agents.map((a) => ({ value: a.id, label: a.name }))]}
              />
            );
          return <TextField key={f.key} label={f.label} hint={f.hint} type={f.kind === "time" ? "time" : "text"} value={value} onChange={(e) => onChange(e.target.value)} />;
        })}
      </div>
      {error && (
        <p className="alert alert-danger" role="alert">
          {error}
        </p>
      )}
      <div className="modal-footer">
        <Button variant="ghost" onClick={onClose} disabled={saving}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={saving}>
          Save workflow
        </Button>
      </div>
    </form>
  );
}
