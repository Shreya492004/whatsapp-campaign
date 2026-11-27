import { useState, type FormEvent, type KeyboardEvent } from "react";
import { Button } from "../../../components/common/Button";
import { templatesService } from "../../../services/templatesService";
import { formatRelative } from "../../../utils/format";

interface ComposerProps {
  canReply: boolean;
  windowOpen: boolean;
  windowClosesAt: string | null;
  onReply: (text: string) => Promise<boolean>;
  onNote: (text: string) => Promise<boolean>;
  onTemplate: (templateId: string) => Promise<boolean>;
}

/** Reply box. Free-form replies only inside Meta's 24-hour customer service window. */
export function Composer({ canReply, windowOpen, windowClosesAt, onReply, onNote, onTemplate }: ComposerProps) {
  const [mode, setMode] = useState<"reply" | "note">(canReply ? "reply" : "note");
  const [text, setText] = useState("");
  const [templateId, setTemplateId] = useState("");
  const [busy, setBusy] = useState(false);
  const templates = templatesService.listApproved();
  const replyBlocked = mode === "reply" && !windowOpen;

  async function submit(e?: FormEvent) {
    e?.preventDefault();
    if (busy) return;
    setBusy(true);
    const ok = replyBlocked ? await onTemplate(templateId) : mode === "reply" ? await onReply(text) : await onNote(text);
    setBusy(false);
    if (ok) {
      setText("");
      setTemplateId("");
    }
  }

  function onKeyDown(e: KeyboardEvent<HTMLTextAreaElement>) {
    if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) void submit();
  }

  return (
    <form className={`composer${mode === "note" ? " composer-note" : ""}`} onSubmit={submit}>
      <div className="composer-tabs" role="radiogroup" aria-label="Message type">
        {canReply && (
          <button type="button" role="radio" aria-checked={mode === "reply"} onClick={() => setMode("reply")}>
            Reply
          </button>
        )}
        <button type="button" role="radio" aria-checked={mode === "note"} onClick={() => setMode("note")}>
          Internal note
        </button>
        {mode === "reply" && windowOpen && windowClosesAt && <span className="muted-note">Reply window closes {formatRelative(windowClosesAt)}</span>}
      </div>

      {replyBlocked ? (
        <div className="stack-sm">
          <p className="alert alert-warning">
            More than 24 hours have passed since the customer's last message, so WhatsApp only allows an approved template until they reply.
          </p>
          <div className="inline-form">
            <label className="visually-hidden" htmlFor="tpl">
              Approved template
            </label>
            <select id="tpl" className="field-select" value={templateId} onChange={(e) => setTemplateId(e.target.value)}>
              <option value="">Choose an approved template…</option>
              {templates.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.name}
                </option>
              ))}
            </select>
            <Button type="submit" variant="primary" loading={busy} disabled={!templateId}>
              Send template
            </Button>
          </div>
        </div>
      ) : (
        <>
          <label className="visually-hidden" htmlFor="composer-text">
            {mode === "reply" ? "Reply to customer" : "Internal note"}
          </label>
          <textarea
            id="composer-text"
            className="field-input field-textarea"
            rows={3}
            placeholder={mode === "reply" ? "Type a reply… (Ctrl+Enter to send)" : "Visible to your team only. Never sent to the customer."}
            value={text}
            onChange={(e) => setText(e.target.value)}
            onKeyDown={onKeyDown}
          />
          <div className="composer-actions">
            <Button type="submit" variant="primary" loading={busy} disabled={!text.trim()}>
              {mode === "reply" ? "Send" : "Add note"}
            </Button>
          </div>
        </>
      )}
    </form>
  );
}
