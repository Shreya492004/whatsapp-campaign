import { useMemo, useState, type FormEvent } from "react";
import { useNavigate, useParams } from "react-router";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { DataTable } from "../../components/common/DataTable";
import { EmptyState } from "../../components/common/EmptyState";
import { Checkbox, SelectField, Switch, TextField } from "../../components/common/Fields";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { hasPermission } from "../../config/permissions";
import { errorMessage, useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { MAX_STEPS, describeDelay, sequenceLookups, sequencesService, type EnrollmentRow, type SequenceDraft, type SequenceRow } from "../../services/sequencesService";
import { templatesService } from "../../services/templatesService";
import type { DelayUnit, SequenceStep } from "../../types/sequences";
import type { Actor } from "../../types/team";
import { formatDateTime } from "../../utils/time";
import { EXIT_REASON, resumeMessage } from "./sequenceMeta";
import "./sequences.css";

const stepId = () => `st-${crypto.randomUUID().slice(0, 6)}`;

export function SequenceEditorPage({ actor }: { actor: Actor }) {
  const { sequenceId } = useParams();
  const resource = useResource(async () => (sequenceId ? sequencesService.get(actor, sequenceId) : null), [actor, sequenceId]);
  if (!hasPermission(actor.role, "campaigns:view")) {
    return <EmptyState icon="lock" title="Sequences are restricted" message="Your role can't view campaigns." />;
  }
  return (
    <ResourceView resource={resource} loadingLabel="Loading sequence…">
      {(data) => <Editor key={data?.sequence.updatedAt ?? "new"} actor={actor} existing={data?.sequence ?? null} enrollments={data?.enrollments ?? []} onSaved={resource.reload} />}
    </ResourceView>
  );
}

function Editor({ actor, existing, enrollments, onSaved }: { actor: Actor; existing: SequenceRow | null; enrollments: EnrollmentRow[]; onSaved: () => Promise<void> }) {
  const navigate = useNavigate();
  const run = useAction();
  const canManage = hasPermission(actor.role, "campaigns:manage");
  const templates = useMemo(() => templatesService.listApproved(), []);
  const tags = sequenceLookups().tags;
  const segments = sequenceLookups().segments;
  const [draft, setDraft] = useState<SequenceDraft>(() =>
    existing
      ? { name: existing.name, entry: existing.entry, steps: existing.steps, exitOnReply: existing.exitOnReply }
      : {
          name: "",
          entry: segments[0] ? { kind: "segment", segmentId: segments[0].id } : { kind: "tag", tagId: tags[0]?.id ?? "" },
          steps: [{ id: stepId(), delay: 0, unit: "minutes", templateId: templates[0]?.id ?? "" }],
          exitOnReply: true,
        },
  );
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const audience = sequencesService.audienceSize(draft.entry);

  function setStep(index: number, patch: Partial<SequenceStep>) {
    setDraft({ ...draft, steps: draft.steps.map((s, i) => (i === index ? { ...s, ...patch } : s)) });
  }

  function moveStep(from: number, to: number) {
    const steps = [...draft.steps];
    const [s] = steps.splice(from, 1);
    steps.splice(to, 0, s);
    setDraft({ ...draft, steps });
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      const saved = await sequencesService.save(actor, draft, existing?.id);
      if (existing) await onSaved();
      else navigate(`/app/sequences/${saved.id}`, { replace: true });
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "Sequences", existing ? existing.name : "New sequence"]}
        title={existing ? existing.name : "New sequence"}
        description="Each contact moves through the messages on their own clock, starting when they join."
        actions={
          existing &&
          canManage && (
            <span className="inline-switch">
              <Switch
                label={existing.enabled ? "Pause sequence" : "Start sequence"}
                checked={existing.enabled}
                onChange={async (on) => {
                  let caughtUp = 0;
                  const ok = await run(
                    async () => (caughtUp = await sequencesService.setEnabled(actor, existing.id, on)),
                    () => (on ? resumeMessage("Sequence running.", caughtUp) : "Sequence paused."),
                  );
                  if (ok) await onSaved();
                }}
              />
              <span className="muted-note">{existing.enabled ? "Running" : "Paused"}</span>
            </span>
          )
        }
      />

      <div className="seq-layout">
        <form className="panel form seq-form" onSubmit={submit} noValidate>
          <fieldset className="seq-fieldset" disabled={!canManage}>
            <TextField label="Name" placeholder="New customer welcome" value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
            <div className="form-grid">
              <SelectField
                label="Contacts join when"
                value={draft.entry.kind}
                onChange={(e) =>
                  setDraft({ ...draft, entry: e.target.value === "tag" ? { kind: "tag", tagId: tags[0]?.id ?? "" } : { kind: "segment", segmentId: segments[0]?.id ?? "" } })
                }
                options={[
                  { value: "segment", label: "They match a contact list", disabled: segments.length === 0 },
                  { value: "tag", label: "They get a tag", disabled: tags.length === 0 },
                ]}
              />
              {draft.entry.kind === "tag" ? (
                <SelectField label="Tag" value={draft.entry.tagId} onChange={(e) => setDraft({ ...draft, entry: { kind: "tag", tagId: e.target.value } })} options={tags.map((t) => ({ value: t.id, label: t.name }))} />
              ) : (
                <SelectField label="List" value={draft.entry.segmentId} onChange={(e) => setDraft({ ...draft, entry: { kind: "segment", segmentId: e.target.value } })} options={segments.map((s) => ({ value: s.id, label: s.name }))} />
              )}
            </div>
            <p className="muted-note">
              {audience} opted-in contact{audience === 1 ? "" : "s"} match right now. Contacts without opt-in are never enrolled.
            </p>
            <Checkbox
              label="Stop when the contact replies"
              description="Recommended. Once someone answers, an agent should take over instead of more automated messages."
              checked={draft.exitOnReply}
              onChange={(exitOnReply) => setDraft({ ...draft, exitOnReply })}
            />

            <h2 className="section-heading">Messages</h2>
            {templates.length === 0 && <p className="alert alert-warning">There are no approved templates yet. Sequences can only send approved templates.</p>}
            <ol className="seq-steps">
              {draft.steps.map((step, i) => (
                <li key={step.id} className="seq-step">
                  <span className="seq-step-num">{i + 1}</span>
                  <div className="seq-step-body">
                    <div className="seq-step-wait">
                      <span className="muted-note">Wait</span>
                      <input
                        className="field-input seq-delay"
                        type="number"
                        min={i === 0 ? 0 : 1}
                        aria-label={`Message ${i + 1} wait`}
                        value={step.delay}
                        onChange={(e) => setStep(i, { delay: Math.max(0, Math.round(Number(e.target.value)) || 0) })}
                      />
                      <select className="field-select" aria-label={`Message ${i + 1} wait unit`} value={step.unit} onChange={(e) => setStep(i, { unit: e.target.value as DelayUnit })}>
                        <option value="minutes">minutes</option>
                        <option value="hours">hours</option>
                        <option value="days">days</option>
                      </select>
                      <span className="muted-note">{i === 0 ? "after joining" : "after the previous message"}</span>
                    </div>
                    <select className="field-select" aria-label={`Message ${i + 1} template`} value={step.templateId} onChange={(e) => setStep(i, { templateId: e.target.value })}>
                      <option value="">Choose an approved template…</option>
                      {templates.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.name} · {t.category}
                        </option>
                      ))}
                    </select>
                    {existing && existing.stats.steps[i] && (
                      <span className="muted-note">
                        {existing.stats.steps[i].sent} sent · {existing.stats.steps[i].waiting} waiting
                      </span>
                    )}
                  </div>
                  {canManage && (
                    <div className="seq-step-actions">
                      <Button size="sm" variant="ghost" aria-label={`Move message ${i + 1} up`} disabled={i === 0} onClick={() => moveStep(i, i - 1)}>
                        ↑
                      </Button>
                      <Button size="sm" variant="ghost" aria-label={`Move message ${i + 1} down`} disabled={i === draft.steps.length - 1} onClick={() => moveStep(i, i + 1)}>
                        ↓
                      </Button>
                      <Button size="sm" variant="ghost" icon="trash" aria-label={`Remove message ${i + 1}`} disabled={draft.steps.length === 1} onClick={() => setDraft({ ...draft, steps: draft.steps.filter((_, x) => x !== i) })} />
                    </div>
                  )}
                </li>
              ))}
            </ol>
            {canManage && (
              <Button
                variant="secondary"
                icon="plus"
                disabled={draft.steps.length >= MAX_STEPS}
                onClick={() => setDraft({ ...draft, steps: [...draft.steps, { id: stepId(), delay: 1, unit: "days", templateId: templates[0]?.id ?? "" }] })}
              >
                Add message
              </Button>
            )}
          </fieldset>
          {error && <p className="alert alert-danger">{error}</p>}
          {canManage && (
            <div className="row seq-actions">
              {existing && (
                <Button
                  variant="ghost"
                  className="btn-text-danger"
                  onClick={() =>
                    setConfirm({
                      title: `Delete "${existing.name}"?`,
                      message: "Nobody receives further messages from it. Messages already sent aren't affected.",
                      confirmLabel: "Delete",
                      destructive: true,
                      onConfirm: async () => {
                        if (await run(() => sequencesService.remove(actor, existing.id), "Sequence deleted.")) navigate("/app/sequences");
                      },
                    })
                  }
                >
                  Delete sequence
                </Button>
              )}
              <Button variant="secondary" onClick={() => navigate("/app/sequences")}>
                Cancel
              </Button>
              <Button type="submit" variant="primary" loading={saving}>
                {existing ? "Save changes" : "Create sequence"}
              </Button>
            </div>
          )}
          {!existing && <p className="muted-note">New sequences start paused. Turn it on after saving to enrol matching contacts.</p>}
        </form>

        <aside className="panel seq-timeline" aria-label="Timeline">
          <h2 className="panel-title">Timeline for one contact</h2>
          <ol className="seq-timeline-list">
            <li>
              <strong>Joins</strong>
              <span className="muted-note">{draft.entry.kind === "tag" ? "Gets the tag" : "Matches the list"} and has opted in</span>
            </li>
            {draft.steps.map((s, i) => (
              <li key={s.id}>
                <strong>{templatesService.listApproved().find((t) => t.id === s.templateId)?.name ?? "No template"}</strong>
                <span className="muted-note">{describeDelay(s, i)}</span>
              </li>
            ))}
            <li>
              <strong>Finished</strong>
              <span className="muted-note">{draft.exitOnReply ? "Or earlier, as soon as they reply or opt out" : "Or earlier if they opt out"}</span>
            </li>
          </ol>
        </aside>
      </div>

      {existing && (
        <section className="stack seq-enrolled">
          <h2 className="section-heading">Enrolled contacts ({enrollments.length})</h2>
          {enrollments.length === 0 ? (
            <p className="muted-note">{existing.enabled ? "Nobody matches the entry rule yet." : "Turn the sequence on to enrol matching contacts."}</p>
          ) : (
            <DataTable<EnrollmentRow>
              caption="Enrolled contacts"
              rows={enrollments}
              rowKey={(e) => e.contactId}
              columns={[
                { key: "name", header: "Contact", render: (e) => e.contactName },
                { key: "joined", header: "Joined", render: (e) => formatDateTime(e.enrolledAt) },
                { key: "progress", header: "Messages sent", render: (e) => `${e.sent} of ${existing.steps.length}` },
                {
                  key: "status",
                  header: "Status",
                  render: (e) =>
                    e.status === "active" ? (
                      <Badge tone="brand">In progress</Badge>
                    ) : e.status === "completed" ? (
                      <Badge tone="success">Finished</Badge>
                    ) : (
                      <Badge tone="neutral">{e.exitReason ? EXIT_REASON[e.exitReason] : "Left"}</Badge>
                    ),
                },
                { key: "next", header: "Next message", render: (e) => (e.nextStepAt ? formatDateTime(e.nextStepAt) : "—") },
              ]}
            />
          )}
        </section>
      )}
      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}
