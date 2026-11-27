import { KV } from "../../../../components/common/KV";
import { Icon } from "../../../../components/icons/Icon";
import { BUTTON_LABELS } from "../../../../services/templateRules";
import type { TemplateInput } from "../../../../types/templates";
import type { WhatsAppAccount } from "../../../../types/whatsapp";
import { CATEGORY_INFO, CATEGORY_LABELS, HEADER_LABELS, LANGUAGE_LABELS } from "../../templateMeta";

interface ReviewStepProps {
  input: TemplateInput;
  accounts: WhatsAppAccount[];
  errors: string[];
  warnings: string[];
}

/** Step 3: summary, blocking problems and advice before submitting for review. */
export function ReviewStep({ input, accounts, errors, warnings }: ReviewStepProps) {
  const account = accounts.find((a) => a.id === input.accountId);
  return (
    <div className="stack">
      <section className="builder-section">
        <h3 className="builder-section-title">Template details</h3>
        <dl className="kv kv-wide">
          <KV label="Name">
            <span className="mono">{input.name || "—"}</span>
          </KV>
          <KV label="Category">
            {CATEGORY_LABELS[input.category]} · {CATEGORY_INFO[input.category].type}
          </KV>
          <KV label="Language">{LANGUAGE_LABELS[input.language]}</KV>
          <KV label="WhatsApp account">{account ? `${account.displayName} (${account.phoneNumber})` : "—"}</KV>
          {input.category !== "authentication" && <KV label="Header">{HEADER_LABELS[input.headerFormat]}</KV>}
          <KV label="Variables">{input.variables.length ? input.variables.map((v) => `{{${v.index}}} ${v.label}`).join(", ") : "None"}</KV>
          <KV label="Buttons">{input.buttons.length ? input.buttons.map((b) => `${b.text} (${BUTTON_LABELS[b.type]})`).join(", ") : "None"}</KV>
        </dl>
      </section>

      <section className="builder-section">
        <h3 className="builder-section-title">Checks</h3>
        {errors.length === 0 ? (
          <p className="check-ok">
            <Icon name="check" className="btn-icon" /> Ready to submit. Meta usually reviews templates within minutes, but it can take up to 24 hours.
          </p>
        ) : (
          <ul className="check-list">
            {errors.map((e) => (
              <li key={e} className="check-error">
                <Icon name="alert" className="btn-icon" />
                {e}
              </li>
            ))}
          </ul>
        )}
        {warnings.length > 0 && (
          <ul className="check-list">
            {warnings.map((w) => (
              <li key={w} className="check-warning">
                <Icon name="alert" className="btn-icon" />
                {w}
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
