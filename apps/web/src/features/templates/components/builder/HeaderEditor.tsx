import type { ChangeEvent } from "react";
import { HEADER_LIMIT } from "../../../../services/templateRules";
import type { HeaderFormat, TemplateInput } from "../../../../types/templates";
import { HEADER_LABELS, MEDIA_ACCEPT } from "../../templateMeta";

interface HeaderEditorProps {
  input: TemplateInput;
  onChange: (patch: Partial<TemplateInput>) => void;
}

const FORMATS: HeaderFormat[] = ["none", "text", "image", "video", "document", "location"];
const MEDIA_HINTS: Partial<Record<HeaderFormat, string>> = {
  image: "JPG or PNG, up to 5 MB.",
  video: "MP4, up to 16 MB.",
  document: "PDF, up to 100 MB.",
};

/** Optional header: text, a media sample (image, video, document) or a location. */
export function HeaderEditor({ input, onChange }: HeaderEditorProps) {
  const media = input.headerFormat === "image" || input.headerFormat === "video" || input.headerFormat === "document";

  function onFile(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (file) onChange({ headerMediaName: file.name });
  }

  return (
    <section className="builder-section">
      <div className="label-row">
        <h3 className="builder-section-title">
          Header <span className="optional">Optional</span>
        </h3>
      </div>
      <p className="muted-note">Add a title or choose the type of media you'll send with this message.</p>
      <div className="segmented header-formats" role="radiogroup" aria-label="Header type">
        {FORMATS.map((f) => (
          <button key={f} type="button" role="radio" aria-checked={input.headerFormat === f} onClick={() => onChange({ headerFormat: f })}>
            {HEADER_LABELS[f]}
          </button>
        ))}
      </div>

      {input.headerFormat === "text" && (
        <div className="field">
          <label className="visually-hidden" htmlFor="header-text">
            Header text
          </label>
          <input
            id="header-text"
            className="field-input"
            maxLength={HEADER_LIMIT}
            placeholder="e.g. Your order is confirmed"
            value={input.header}
            onChange={(e) => onChange({ header: e.target.value })}
          />
          <span className="field-hint counter">
            {input.header.length}/{HEADER_LIMIT}
          </span>
        </div>
      )}

      {media && (
        <div className="media-sample">
          <label className="btn btn-secondary btn-sm">
            {input.headerMediaName ? "Replace sample" : `Upload sample ${input.headerFormat}`}
            <input type="file" className="visually-hidden" accept={MEDIA_ACCEPT[input.headerFormat]} onChange={onFile} />
          </label>
          <span className="muted-note">
            {input.headerMediaName ? `Sample: ${input.headerMediaName}` : "Meta needs a sample to review the template."} {MEDIA_HINTS[input.headerFormat]}
          </span>
          <p className="field-hint">You choose the actual {input.headerFormat} each time you send a campaign.</p>
        </div>
      )}

      {input.headerFormat === "location" && (
        <p className="field-hint">The location (map pin, name and address) is added when the message is sent.</p>
      )}
    </section>
  );
}
