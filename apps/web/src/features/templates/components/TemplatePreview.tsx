import { useState } from "react";
import { Icon, type IconName } from "../../../components/icons/Icon";
import type { HeaderFormat, TemplateButton } from "../../../types/templates";
import { renderWhatsAppText } from "../whatsappText";

interface TemplatePreviewProps {
  headerFormat?: HeaderFormat;
  header: string;
  headerMediaName?: string | null;
  body: string;
  footer: string;
  buttons: TemplateButton[];
  businessName?: string;
}

const BUTTON_ICONS: Partial<Record<TemplateButton["type"], IconName>> = {
  url: "globe",
  phone: "phone",
  copy_code: "file",
  otp: "file",
};

const MEDIA_ICONS: Partial<Record<HeaderFormat, IconName>> = {
  image: "upload",
  video: "play",
  document: "file",
  location: "globe",
};

/**
 * Chat-style preview of a template. Like WhatsApp, up to three buttons show
 * under the message; more collapse into "See all options".
 */
export function TemplatePreview({ headerFormat, header, headerMediaName, body, footer, buttons, businessName = "Your business" }: TemplatePreviewProps) {
  const [showAll, setShowAll] = useState(false);
  const format: HeaderFormat = headerFormat ?? (header ? "text" : "none");
  const visible = buttons.length > 3 && !showAll ? buttons.slice(0, 2) : buttons;

  return (
    <div className="wa-preview" aria-label="Message preview">
      <div className="wa-header">
        <span className="wa-avatar" aria-hidden="true">
          <Icon name="chat" className="btn-icon" />
        </span>
        {businessName}
      </div>
      <div className="wa-chat">
        <div className="wa-bubble">
          {format === "text" && header && <p className="wa-title">{header}</p>}
          {MEDIA_ICONS[format] && (
            <div className={`wa-media wa-media-${format}`}>
              <Icon name={MEDIA_ICONS[format]!} className="wa-media-icon" />
              <span>{format === "location" ? "Location map" : (headerMediaName ?? `Sample ${format}`)}</span>
            </div>
          )}
          <p className="wa-body">{body ? renderWhatsAppText(body) : <span className="muted-note">Your message appears here.</span>}</p>
          {footer && <p className="wa-footer">{footer}</p>}
          <span className="wa-time">12:30</span>
        </div>
        {visible.map((b, i) => (
          <div key={i} className="wa-button">
            {BUTTON_ICONS[b.type] ? <Icon name={BUTTON_ICONS[b.type]!} className="btn-icon" /> : <Icon name="arrowLeft" className="btn-icon wa-reply-icon" />}
            {b.text || "Button"}
          </div>
        ))}
        {buttons.length > 3 && !showAll && (
          <button type="button" className="wa-button wa-see-all" onClick={() => setShowAll(true)}>
            <Icon name="list" className="btn-icon" />
            See all options
          </button>
        )}
      </div>
    </div>
  );
}
