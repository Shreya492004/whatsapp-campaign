import { Button } from "../../../components/common/Button";
import {
  BUTTON_LABELS,
  BUTTON_TEXT_LIMIT,
  MAX_BUTTONS,
  OFFER_CODE_LIMIT,
  QUICK_REPLY_TYPES,
  canAddButton,
  groupButtons,
} from "../../../services/templateRules";
import type { TemplateButton, TemplateButtonType, TemplateCategory } from "../../../types/templates";

interface ButtonsEditorProps {
  buttons: TemplateButton[];
  category: TemplateCategory;
  disabled: boolean;
  onChange: (buttons: TemplateButton[]) => void;
}

const DEFAULTS: Record<TemplateButtonType, TemplateButton> = {
  quick_reply: { type: "quick_reply", text: "", value: "" },
  marketing_opt_out: { type: "marketing_opt_out", text: "Stop promotions", value: "" },
  url: { type: "url", text: "Visit website", value: "https://" },
  phone: { type: "phone", text: "Call us", value: "" },
  copy_code: { type: "copy_code", text: "Copy offer code", value: "" },
  otp: { type: "otp", text: "Copy code", value: "" },
};

const GROUPS: { label: string; types: TemplateButtonType[] }[] = [
  { label: "Quick reply buttons", types: ["quick_reply", "marketing_opt_out"] },
  { label: "Call-to-action buttons", types: ["url", "phone", "copy_code"] },
];

/**
 * Buttons let customers respond or take action. Up to 10 in total: quick
 * replies are kept together, with at most 2 website, 1 phone and 1 offer-code
 * button. Opt-out and offer-code buttons are for Marketing templates only.
 */
export function ButtonsEditor({ buttons, category, disabled, onChange }: ButtonsEditorProps) {
  const update = (i: number, patch: Partial<TemplateButton>) => onChange(buttons.map((b, j) => (j === i ? { ...b, ...patch } : b)));
  const add = (type: TemplateButtonType) => onChange(groupButtons([...buttons, { ...DEFAULTS[type] }]));

  return (
    <section className="builder-section">
      <h3 className="builder-section-title">
        Buttons <span className="optional">Optional</span>
      </h3>
      <p className="muted-note">
        Create buttons that let customers reply or take action. {buttons.length}/{MAX_BUTTONS} used.
      </p>

      <div className="stack-sm">
        {buttons.map((b, i) => {
          const isQuick = QUICK_REPLY_TYPES.includes(b.type);
          const startsGroup = i === 0 || QUICK_REPLY_TYPES.includes(buttons[i - 1].type) !== isQuick;
          return (
            <div key={i}>
              {startsGroup && <p className="button-group-label">{isQuick ? "Quick replies" : "Call to action"}</p>}
              <div className="button-row">
                <span className="button-type">{BUTTON_LABELS[b.type]}</span>
                <input
                  className="field-input"
                  aria-label={`Button ${i + 1} text`}
                  placeholder="Button text"
                  maxLength={BUTTON_TEXT_LIMIT}
                  value={b.text}
                  disabled={disabled}
                  onChange={(e) => update(i, { text: e.target.value })}
                />
                {b.type === "url" && (
                  <input
                    className="field-input"
                    aria-label={`Button ${i + 1} website`}
                    placeholder="https://www.example.com"
                    value={b.value}
                    disabled={disabled}
                    onChange={(e) => update(i, { value: e.target.value.trim() })}
                  />
                )}
                {b.type === "phone" && (
                  <input
                    className="field-input"
                    type="tel"
                    aria-label={`Button ${i + 1} phone number`}
                    placeholder="+91 98765 43210"
                    value={b.value}
                    disabled={disabled}
                    onChange={(e) => update(i, { value: e.target.value })}
                  />
                )}
                {b.type === "copy_code" && (
                  <input
                    className="field-input"
                    aria-label={`Button ${i + 1} offer code`}
                    placeholder="e.g. SAVE20"
                    maxLength={OFFER_CODE_LIMIT}
                    value={b.value}
                    disabled={disabled}
                    onChange={(e) => update(i, { value: e.target.value.toUpperCase().replace(/[^A-Z0-9]/g, "") })}
                  />
                )}
                {!disabled && (
                  <Button size="sm" variant="ghost" aria-label={`Remove button ${i + 1}`} onClick={() => onChange(buttons.filter((_, j) => j !== i))}>
                    Remove
                  </Button>
                )}
              </div>
              {b.type === "marketing_opt_out" && <p className="field-hint">Customers who tap this are opted out of marketing messages automatically.</p>}
            </div>
          );
        })}
      </div>

      {!disabled && (
        <div className="add-button">
          <label className="visually-hidden" htmlFor="add-button">
            Add a button
          </label>
          <select id="add-button" className="field-select" value="" disabled={buttons.length >= MAX_BUTTONS} onChange={(e) => e.target.value && add(e.target.value as TemplateButtonType)}>
            <option value="">{buttons.length >= MAX_BUTTONS ? "Button limit reached" : "+ Add a button"}</option>
            {GROUPS.map((g) => (
              <optgroup key={g.label} label={g.label}>
                {g.types.map((t) => (
                  <option key={t} value={t} disabled={!canAddButton(buttons, t, category)}>
                    {BUTTON_LABELS[t]}
                    {(t === "copy_code" || t === "marketing_opt_out") && category !== "marketing" ? " (Marketing only)" : ""}
                  </option>
                ))}
              </optgroup>
            ))}
          </select>
          <span className="field-hint">Max 2 website, 1 phone and 1 offer-code button.</span>
        </div>
      )}
    </section>
  );
}
