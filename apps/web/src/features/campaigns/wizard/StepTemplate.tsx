import { Link } from "react-router";
import { EmptyState } from "../../../components/common/EmptyState";
import type { MessageTemplate } from "../../../types/templates";
import { CATEGORY_LABELS, LANGUAGE_LABELS } from "../../templates/templateMeta";

interface StepTemplateProps {
  templates: MessageTemplate[];
  accountId: string;
  value: string;
  onChange: (template: MessageTemplate) => void;
}

/** Only approved templates for the chosen account are offered (plan §6.4). */
export function StepTemplate({ templates, accountId, value, onChange }: StepTemplateProps) {
  // Authentication (one-time code) templates are sent by your systems, not in campaigns.
  const eligible = templates.filter((t) => t.status === "approved" && t.accountId === accountId && t.category !== "authentication");

  if (eligible.length === 0) {
    return (
      <EmptyState
        icon="file"
        title="No approved templates for this account"
        message="Campaigns can only use templates Meta has approved."
        action={
          <Link className="btn btn-secondary btn-md" to="/app/templates/new">
            Create a template
          </Link>
        }
      />
    );
  }

  return (
    <fieldset className="fieldset">
      <legend className="field-label">Approved templates</legend>
      <div className="choice-list">
        {eligible.map((t) => (
          <label key={t.id} className="role-option">
            <input type="radio" name="template" checked={value === t.id} onChange={() => onChange(t)} />
            <span>
              <span className="role-option-title mono">{t.name}</span>
              <span className="role-option-description">
                {CATEGORY_LABELS[t.category]} · {LANGUAGE_LABELS[t.language]} · {t.body.slice(0, 110)}
                {t.body.length > 110 ? "…" : ""}
              </span>
            </span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}
