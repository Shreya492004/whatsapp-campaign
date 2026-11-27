import { Checkbox } from "../../../components/common/Fields";
import { campaignsService } from "../../../services/campaignsService";
import type { CampaignAudience } from "../../../types/campaigns";
import type { Segment, Tag } from "../../../types/contacts";

interface StepAudienceProps {
  audience: CampaignAudience;
  tags: Tag[];
  segments: Segment[];
  onChange: (audience: CampaignAudience) => void;
}

export function StepAudience({ audience, tags, segments, onChange }: StepAudienceProps) {
  const summary = campaignsService.eligibility(audience);

  return (
    <div className="stack">
      <fieldset className="fieldset">
        <legend className="field-label">Who should receive this campaign?</legend>
        <div className="choice-list">
          <label className="role-option">
            <input type="radio" name="audience" checked={audience.type === "all"} onChange={() => onChange({ ...audience, type: "all" })} />
            <span>
              <span className="role-option-title">All contacts</span>
              <span className="role-option-description">Everyone in Contacts who has opted in.</span>
            </span>
          </label>
          <label className="role-option">
            <input type="radio" name="audience" disabled={tags.length === 0} checked={audience.type === "tags"} onChange={() => onChange({ ...audience, type: "tags" })} />
            <span>
              <span className="role-option-title">Contacts with tags</span>
              <span className="role-option-description">{tags.length ? "Anyone with at least one of the chosen tags." : "No tags yet. Add them in Contacts → Tags & fields."}</span>
            </span>
          </label>
          <label className="role-option">
            <input
              type="radio"
              name="audience"
              disabled={segments.length === 0}
              checked={audience.type === "segment"}
              onChange={() => onChange({ ...audience, type: "segment", segmentId: audience.segmentId ?? segments[0]?.id ?? null })}
            />
            <span>
              <span className="role-option-title">A saved list</span>
              <span className="role-option-description">{segments.length ? "Reuse a list built from rules." : "No saved lists yet."}</span>
            </span>
          </label>
        </div>
      </fieldset>

      {audience.type === "tags" && (
        <div className="check-grid">
          {tags.map((t) => (
            <Checkbox
              key={t.id}
              label={t.name}
              checked={audience.tagIds.includes(t.id)}
              onChange={(checked) => onChange({ ...audience, tagIds: checked ? [...audience.tagIds, t.id] : audience.tagIds.filter((x) => x !== t.id) })}
            />
          ))}
        </div>
      )}

      {audience.type === "segment" && (
        <label className="field">
          <span className="field-label">Saved list</span>
          <select className="field-select" value={audience.segmentId ?? ""} onChange={(e) => onChange({ ...audience, segmentId: e.target.value })}>
            {segments.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name}
              </option>
            ))}
          </select>
        </label>
      )}

      <div className="eligibility" aria-live="polite">
        <div>
          <span className="big-number">{summary.eligible}</span>
          <span className="muted-note">eligible recipients</span>
        </div>
        <ul className="eligibility-list">
          <li>{summary.matched} contacts match this audience</li>
          <li>{summary.optedOut} excluded: opted out</li>
          <li>{summary.noConsent} excluded: no consent recorded</li>
        </ul>
      </div>
    </div>
  );
}
