import { useState } from "react";
import { Button } from "../../../components/common/Button";
import { Checkbox } from "../../../components/common/Fields";
import { KV } from "../../../components/common/KV";
import { useAction } from "../../../hooks/useAction";
import { campaignsService, previewMessage } from "../../../services/campaignsService";
import type { CampaignDraft } from "../../../types/campaigns";
import type { Segment, Tag } from "../../../types/contacts";
import type { MessageTemplate } from "../../../types/templates";
import type { Actor } from "../../../types/team";
import type { WhatsAppAccount } from "../../../types/whatsapp";
import { BROWSER_TIMEZONE } from "../../../utils/time";
import { TemplatePreview } from "../../templates/components/TemplatePreview";
import { describeAudience } from "../campaignMeta";

export interface ScheduleChoice {
  mode: "now" | "later";
  at: string;
}

interface StepReviewProps {
  actor: Actor;
  draft: CampaignDraft;
  template: MessageTemplate;
  account: WhatsAppAccount;
  tags: Tag[];
  segments: Segment[];
  schedulingAllowed: boolean;
  planName: string;
  schedule: ScheduleChoice;
  confirmed: boolean;
  onSchedule: (s: ScheduleChoice) => void;
  onConfirm: (v: boolean) => void;
}

export function StepReview(props: StepReviewProps) {
  const { actor, draft, template, account, tags, segments, schedulingAllowed, planName, schedule, confirmed, onSchedule, onConfirm } = props;
  const run = useAction();
  const [testPhone, setTestPhone] = useState("");
  const summary = campaignsService.eligibility(draft.audience);
  const samples = campaignsService.sampleRecipients(draft.audience);
  const [sampleIndex, setSampleIndex] = useState(0);
  const sample = samples[sampleIndex];
  const minDate = new Date(Date.now() + 5 * 60_000);
  const minLocal = new Date(minDate.getTime() - minDate.getTimezoneOffset() * 60_000).toISOString().slice(0, 16);

  return (
    <div className="review-grid">
      <div className="stack">
        <dl className="kv kv-wide">
          <KV label="Campaign">{draft.name}</KV>
          <KV label="Send from">
            {account.displayName} ({account.phoneNumber})
          </KV>
          <KV label="Audience">{describeAudience(draft.audience, tags, segments)}</KV>
          <KV label="Recipients">
            <strong>{summary.eligible}</strong> eligible · {summary.optedOut + summary.noConsent} excluded
          </KV>
          <KV label="Template">
            <span className="mono">{template.name}</span>
          </KV>
        </dl>

        <fieldset className="fieldset">
          <legend className="field-label">When to send</legend>
          <div className="choice-list">
            <label className="role-option">
              <input type="radio" name="when" checked={schedule.mode === "now"} onChange={() => onSchedule({ ...schedule, mode: "now" })} />
              <span>
                <span className="role-option-title">Send now</span>
                <span className="role-option-description">Messages are queued immediately and sent within rate limits.</span>
              </span>
            </label>
            <label className="role-option">
              <input type="radio" name="when" disabled={!schedulingAllowed} checked={schedule.mode === "later"} onChange={() => onSchedule({ ...schedule, mode: "later" })} />
              <span>
                <span className="role-option-title">Schedule</span>
                <span className="role-option-description">
                  {schedulingAllowed ? `Times are in your timezone: ${BROWSER_TIMEZONE}.` : `Scheduling isn't included in the ${planName} plan.`}
                </span>
              </span>
            </label>
          </div>
          {schedule.mode === "later" && (
            <label className="field">
              <span className="field-label">Send at ({BROWSER_TIMEZONE})</span>
              <input className="field-input" type="datetime-local" min={minLocal} value={schedule.at} onChange={(e) => onSchedule({ ...schedule, at: e.target.value })} />
            </label>
          )}
        </fieldset>

        <div className="inline-form">
          <label className="visually-hidden" htmlFor="test-phone">
            Test phone number
          </label>
          <input id="test-phone" className="field-input" type="tel" placeholder="+91… send a test to yourself" value={testPhone} onChange={(e) => setTestPhone(e.target.value)} />
          <Button variant="secondary" onClick={() => run(() => campaignsService.sendTest(actor, draft, testPhone.trim()), `Test message sent to ${testPhone.trim()}.`)}>
            Send test
          </Button>
        </div>

        <Checkbox
          checked={confirmed}
          onChange={onConfirm}
          label={`Send to ${summary.eligible} people who opted in to WhatsApp messages from us`}
          description="Meta charges for these messages separately from your Zenvora plan."
        />
      </div>

      <aside className="stack">
        <div className="label-row">
          <span className="field-label">Preview</span>
          {samples.length > 1 && (
            <select className="field-select" aria-label="Preview recipient" value={sampleIndex} onChange={(e) => setSampleIndex(Number(e.target.value))}>
              {samples.map((s, i) => (
                <option key={s.id} value={i}>
                  {s.name}
                </option>
              ))}
            </select>
          )}
        </div>
        <TemplatePreview
          headerFormat={template.headerFormat}
          header={template.header}
          headerMediaName={template.headerMediaName}
          body={sample ? previewMessage(sample, template.body, draft.variableMap) : template.body}
          footer={template.footer}
          buttons={template.buttons}
          businessName={account.displayName}
        />
      </aside>
    </div>
  );
}
