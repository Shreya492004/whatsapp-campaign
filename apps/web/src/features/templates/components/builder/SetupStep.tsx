import { SelectField, TextField } from "../../../../components/common/Fields";
import { Icon } from "../../../../components/icons/Icon";
import { NAME_LIMIT } from "../../../../services/templateRules";
import type { TemplateCategory, TemplateInput, TemplateLanguage } from "../../../../types/templates";
import type { WhatsAppAccount } from "../../../../types/whatsapp";
import { CATEGORY_INFO, CATEGORY_LABELS, LANGUAGE_LABELS } from "../../templateMeta";

interface SetupStepProps {
  input: TemplateInput;
  accounts: WhatsAppAccount[];
  onCategory: (category: TemplateCategory) => void;
  onChange: (patch: Partial<TemplateInput>) => void;
}

/** Step 1: choose the category and template type, then name, language and account. */
export function SetupStep({ input, accounts, onCategory, onChange }: SetupStepProps) {
  return (
    <div className="stack">
      <fieldset className="fieldset">
        <legend className="field-label">Category</legend>
        <p className="muted-note">Choose what this message is for. The category decides which features you can use and how Meta reviews and prices it.</p>
        <div className="category-grid">
          {(Object.keys(CATEGORY_INFO) as TemplateCategory[]).map((c) => {
            const info = CATEGORY_INFO[c];
            return (
              <label key={c} className={`category-card${input.category === c ? " is-selected" : ""}`}>
                <input type="radio" name="category" className="visually-hidden" checked={input.category === c} onChange={() => onCategory(c)} />
                <span className="category-icon" aria-hidden="true">
                  <Icon name={info.icon} />
                </span>
                <span className="category-title">{CATEGORY_LABELS[c]}</span>
                <span className="category-desc">{info.description}</span>
                <span className="category-examples">e.g. {info.examples}</span>
              </label>
            );
          })}
        </div>
      </fieldset>

      <div className="type-card">
        <span className="field-label">Template type</span>
        <div className="role-option is-selected-option">
          <Icon name="check" className="btn-icon" />
          <span>
            <span className="role-option-title">{CATEGORY_INFO[input.category].type}</span>
            <span className="role-option-description">{CATEGORY_INFO[input.category].typeDescription}</span>
          </span>
        </div>
      </div>

      <div className="form-grid">
        <TextField
          label="Template name"
          value={input.name}
          placeholder="e.g. order_confirmation"
          maxLength={NAME_LIMIT}
          hint="Lowercase letters, numbers and underscores. Spaces become underscores."
          onChange={(e) => onChange({ name: e.target.value.toLowerCase().replace(/\s+/g, "_").replace(/[^a-z0-9_]/g, "") })}
        />
        <SelectField
          label="Language"
          value={input.language}
          onChange={(e) => onChange({ language: e.target.value as TemplateLanguage })}
          options={Object.entries(LANGUAGE_LABELS).map(([value, label]) => ({ value, label }))}
          hint="Create one template per language with the same name."
        />
        <SelectField
          label="WhatsApp account"
          value={input.accountId}
          onChange={(e) => onChange({ accountId: e.target.value })}
          options={accounts.length ? accounts.map((a) => ({ value: a.id, label: `${a.displayName} (${a.phoneNumber})` })) : [{ value: "", label: "Connect a WhatsApp account first" }]}
        />
      </div>
    </div>
  );
}
