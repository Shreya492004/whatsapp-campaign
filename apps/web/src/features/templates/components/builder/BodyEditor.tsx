import { useRef } from "react";
import { BODY_LIMIT, FOOTER_LIMIT, placeholdersIn } from "../../../../services/templateRules";
import type { TemplateInput } from "../../../../types/templates";
import type { VariableSource } from "../../templateMeta";
import { wrapSelection } from "../../whatsappText";
import { VariablesEditor } from "../VariablesEditor";

interface BodyEditorProps {
  input: TemplateInput;
  sources: VariableSource[];
  onChange: (patch: Partial<TemplateInput>) => void;
}

const FORMATS: { marker: string; label: string; display: string; className: string }[] = [
  { marker: "*", label: "Bold", display: "B", className: "fmt-bold" },
  { marker: "_", label: "Italic", display: "I", className: "fmt-italic" },
  { marker: "~", label: "Strikethrough", display: "S", className: "fmt-strike" },
  { marker: "```", label: "Monospace", display: "</>", className: "fmt-mono" },
];

/** Body with formatting toolbar and Insert variable, plus sample values, then footer. */
export function BodyEditor({ input, sources, onChange }: BodyEditorProps) {
  const ref = useRef<HTMLTextAreaElement>(null);

  function focusAt(caret: number) {
    requestAnimationFrame(() => {
      ref.current?.focus();
      ref.current?.setSelectionRange(caret, caret);
    });
  }

  function format(marker: string) {
    const { value, caret } = wrapSelection(ref.current, input.body, marker);
    onChange({ body: value });
    focusAt(caret);
  }

  function insertVariable(source: string) {
    const s = sources.find((x) => x.source === source);
    if (!s) return;
    const next = Math.max(0, ...placeholdersIn(input.body)) + 1;
    const token = `{{${next}}}`;
    const start = ref.current?.selectionStart ?? input.body.length;
    const end = ref.current?.selectionEnd ?? input.body.length;
    onChange({
      body: input.body.slice(0, start) + token + input.body.slice(end),
      variables: [...input.variables.filter((v) => v.index !== next), { index: next, label: s.label, source: s.source, sample: s.sample }],
    });
    focusAt(start + token.length);
  }

  return (
    <>
      <section className="builder-section">
        <h3 className="builder-section-title">Body</h3>
        <p className="muted-note">Enter the text of your message. Use variables to personalise it for each customer.</p>
        <div className="body-toolbar" role="toolbar" aria-label="Text formatting">
          {FORMATS.map((f) => (
            <button key={f.label} type="button" className={`fmt-btn ${f.className}`} aria-label={f.label} title={f.label} onClick={() => format(f.marker)}>
              {f.display}
            </button>
          ))}
          <span className="toolbar-sep" aria-hidden="true" />
          <select className="field-select insert-variable" aria-label="Add variable" value="" onChange={(e) => insertVariable(e.target.value)}>
            <option value="">+ Add variable</option>
            {sources.map((s) => (
              <option key={s.source} value={s.source}>
                {s.label}
              </option>
            ))}
          </select>
        </div>
        <label className="visually-hidden" htmlFor="template-body">
          Body text
        </label>
        <textarea
          id="template-body"
          ref={ref}
          className="field-input field-textarea body-textarea"
          rows={7}
          maxLength={BODY_LIMIT}
          placeholder={"Hi {{1}}, your order {{2}} is confirmed. We'll message you when it's on the way."}
          value={input.body}
          onChange={(e) => onChange({ body: e.target.value })}
        />
        <span className="field-hint counter">
          {input.body.length}/{BODY_LIMIT} · *bold* _italic_ ~strikethrough~ ```monospace```
        </span>
      </section>

      <section className="builder-section">
        <h3 className="builder-section-title">Variable samples</h3>
        <p className="muted-note">Choose what fills each variable and give an example. Meta uses the examples to review your template.</p>
        <VariablesEditor body={input.body} variables={input.variables} sources={sources} disabled={false} onChange={(variables) => onChange({ variables })} />
      </section>

      <section className="builder-section">
        <h3 className="builder-section-title">
          Footer <span className="optional">Optional</span>
        </h3>
        <p className="muted-note">Add a short line of text to the bottom of your message.</p>
        <label className="visually-hidden" htmlFor="template-footer">
          Footer text
        </label>
        <input
          id="template-footer"
          className="field-input"
          maxLength={FOOTER_LIMIT}
          placeholder={input.category === "marketing" ? "e.g. Reply STOP to opt out" : "e.g. Thank you for choosing us"}
          value={input.footer}
          onChange={(e) => onChange({ footer: e.target.value })}
        />
        <span className="field-hint counter">
          {input.footer.length}/{FOOTER_LIMIT}
        </span>
      </section>
    </>
  );
}
