import { useState } from "react";
import { Link, useNavigate, useSearchParams } from "react-router";
import { Button } from "../../components/common/Button";
import { EmptyState } from "../../components/common/EmptyState";
import { SelectField, TextField } from "../../components/common/Fields";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { useToast } from "../../components/common/Toast";
import { hasPermission } from "../../config/permissions";
import { errorMessage } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { campaignsService } from "../../services/campaignsService";
import { contactsService, type ContactsSnapshot } from "../../services/contactsService";
import { currentPlan } from "../../services/serviceUtils";
import { workspace } from "../../services/workspace";
import { templatesService } from "../../services/templatesService";
import { whatsappService } from "../../services/whatsappService";
import type { Campaign, CampaignDraft } from "../../types/campaigns";
import type { MessageTemplate } from "../../types/templates";
import type { Actor } from "../../types/team";
import { variableSources } from "../templates/templateMeta";
import { StepAudience } from "./wizard/StepAudience";
import { StepPersonalize } from "./wizard/StepPersonalize";
import { StepReview, type ScheduleChoice } from "./wizard/StepReview";
import { StepTemplate } from "./wizard/StepTemplate";
import "./campaigns.css";

const STEPS = ["Setup", "Audience", "Template", "Personalize", "Review & send"] as const;

export function NewCampaignPage({ actor }: { actor: Actor }) {
  const [params] = useSearchParams();
  const draftId = params.get("draft");
  const resource = useResource(async () => {
    const [contacts, templates] = await Promise.all([contactsService.list(actor), templatesService.list(actor)]);
    const draft = draftId ? (await campaignsService.get(actor, draftId)).campaign : null;
    return { contacts, templates, draft };
  }, [actor, draftId]);

  if (!hasPermission(actor.role, "campaigns:manage")) {
    return <EmptyState icon="lock" title="You can't create campaigns" message="Ask a Marketer, Admin or Owner." />;
  }

  return (
    <div className="module-page">
      <ResourceView resource={resource} loadingLabel="Preparing…">
        {({ contacts, templates, draft }) => <Wizard actor={actor} contacts={contacts} templates={templates} existing={draft} />}
      </ResourceView>
    </div>
  );
}

interface WizardProps {
  actor: Actor;
  contacts: ContactsSnapshot;
  templates: MessageTemplate[];
  existing: Campaign | null;
}

function Wizard({ actor, contacts, templates, existing }: WizardProps) {
  const navigate = useNavigate();
  const toast = useToast();
  const accounts = whatsappService.listSendingAccounts();
  const plan = currentPlan();
  const [step, setStep] = useState(0);
  const [draft, setDraft] = useState<CampaignDraft>(() => ({
    name: existing?.name ?? "",
    accountId: existing?.accountId ?? accounts.find((a) => a.isDefault)?.id ?? accounts[0]?.id ?? "",
    templateId: existing?.templateId ?? "",
    audience: existing?.audience ?? { type: contacts.tags.length ? "tags" : "all", tagIds: [], segmentId: null },
    variableMap: existing?.variableMap ?? {},
  }));
  // The campaign planner links here with ?at=YYYY-MM-DDTHH:mm to pre-fill a scheduled time.
  const [schedule, setSchedule] = useState<ScheduleChoice>(() => {
    const at = new URLSearchParams(window.location.search).get("at");
    return at && plan.features.campaignScheduling && new Date(at).getTime() > Date.now() + 60_000 ? { mode: "later", at } : { mode: "now", at: "" };
  });
  const [confirmed, setConfirmed] = useState(false);
  // Generated once per wizard so retries and double-clicks can't send twice.
  const [idempotencyKey] = useState(() => crypto.randomUUID());
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<"draft" | "launch" | null>(null);

  const template = templates.find((t) => t.id === draft.templateId) ?? null;
  const account = accounts.find((a) => a.id === draft.accountId) ?? null;
  const sources = variableSources(contacts.customFields, contacts.contacts);
  const eligible = campaignsService.eligibility(draft.audience).eligible;

  const stepError = (i: number): string | null => {
    if (i === 0) {
      if (!draft.name.trim()) return "Name the campaign.";
      if (!account) return "Connect a WhatsApp account first.";
      if (account.status !== "connected") return `${account.displayName} isn't connected. Reconnect it in WhatsApp Accounts.`;
    }
    if (i === 1) {
      if (draft.audience.type === "tags" && draft.audience.tagIds.length === 0) return "Choose at least one tag.";
      if (eligible === 0) return "No eligible recipients in this audience.";
    }
    if (i === 2 && !template) return "Choose an approved template.";
    if (i === 4) {
      if (schedule.mode === "later" && !schedule.at) return "Pick a date and time.";
      if (!confirmed) return "Confirm the recipients have opted in.";
    }
    return null;
  };

  function next() {
    const problem = stepError(step);
    if (problem) return setError(problem);
    setError(null);
    setStep((s) => Math.min(STEPS.length - 1, s + 1));
  }

  async function saveDraft() {
    setBusy("draft");
    try {
      await campaignsService.saveDraft(actor, draft, existing?.id);
      toast("Draft saved.");
      navigate("/app/campaigns");
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(null);
    }
  }

  async function launch() {
    const problem = stepError(4);
    if (problem) return setError(problem);
    setBusy("launch");
    setError(null);
    try {
      const scheduledAt = schedule.mode === "later" ? new Date(schedule.at).toISOString() : null;
      const c = await campaignsService.launch(actor, draft, { scheduledAt, idempotencyKey }, existing?.id);
      toast(scheduledAt ? "Campaign scheduled." : "Campaign is sending.");
      navigate(`/app/campaigns/${c.id}`);
    } catch (err) {
      setError(errorMessage(err));
      setBusy(null);
    }
  }

  function chooseTemplate(t: MessageTemplate) {
    setDraft((d) => ({ ...d, templateId: t.id, variableMap: Object.fromEntries(t.variables.map((v) => [v.index, v.source])) }));
  }

  return (
    <>
      <PageHeader
        breadcrumbs={["Workspace", "Campaigns", existing ? existing.name : "New campaign"]}
        title={existing ? `Edit draft: ${existing.name}` : "New campaign"}
        actions={
          <>
            <Link className="btn btn-ghost btn-md" to="/app/campaigns">
              Cancel
            </Link>
            <Button onClick={saveDraft} loading={busy === "draft"} disabled={busy !== null || !draft.name.trim()}>
              Save draft
            </Button>
          </>
        }
      />

      <ol className="stepper" aria-label="Campaign steps">
        {STEPS.map((label, i) => (
          <li key={label} className={i === step ? "is-current" : i < step ? "is-done" : undefined} aria-current={i === step ? "step" : undefined}>
            <button type="button" disabled={i > step} onClick={() => { setError(null); setStep(i); }}>
              <span className="stepper-num">{i + 1}</span>
              {label}
            </button>
          </li>
        ))}
      </ol>

      <section className="panel wizard-panel" aria-label={STEPS[step]}>
        {step === 0 && (
          <div className="form-grid">
            <TextField label="Campaign name" value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} placeholder="e.g. Weekend offer" autoFocus />
            <SelectField
              label="Send from WhatsApp account"
              value={draft.accountId}
              onChange={(e) => setDraft({ ...draft, accountId: e.target.value, templateId: "" })}
              options={accounts.map((a) => ({
                value: a.id,
                label: `${a.displayName} (${a.phoneNumber})${a.status !== "connected" ? " · needs reconnect" : ""}`,
              }))}
            />
          </div>
        )}
        {step === 1 && <StepAudience audience={draft.audience} tags={contacts.tags} segments={contacts.segments} onChange={(audience) => setDraft({ ...draft, audience })} />}
        {step === 2 && <StepTemplate templates={templates} accountId={draft.accountId} value={draft.templateId} onChange={chooseTemplate} />}
        {step === 3 && template && <StepPersonalize template={template} sources={sources} variableMap={draft.variableMap} onChange={(variableMap) => setDraft({ ...draft, variableMap })} />}
        {step === 4 && template && account && (
          <StepReview
            actor={actor}
            draft={draft}
            template={template}
            account={account}
            tags={workspace().tags}
            segments={workspace().segments}
            schedulingAllowed={plan.features.campaignScheduling}
            planName={plan.name}
            schedule={schedule}
            confirmed={confirmed}
            onSchedule={setSchedule}
            onConfirm={setConfirmed}
          />
        )}

        {error && (
          <p className="alert alert-danger" role="alert">
            {error}
          </p>
        )}

        <footer className="wizard-footer">
          <Button variant="ghost" icon="arrowLeft" disabled={step === 0 || busy !== null} onClick={() => { setError(null); setStep(step - 1); }}>
            Back
          </Button>
          {step < STEPS.length - 1 ? (
            <Button variant="primary" onClick={next}>
              Continue
            </Button>
          ) : (
            <Button variant="primary" icon="send" loading={busy === "launch"} disabled={busy !== null} onClick={launch}>
              {schedule.mode === "later" ? "Schedule campaign" : `Send to ${eligible} recipients`}
            </Button>
          )}
        </footer>
      </section>
    </>
  );
}
