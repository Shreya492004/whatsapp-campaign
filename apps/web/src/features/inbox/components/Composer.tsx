import { useMemo, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { Button } from "../../../components/common/Button";
import { fillReply, repliesService } from "../../../services/repliesService";
import { templatesService } from "../../../services/templatesService";
import type { Member } from "../../../types/team";
import { formatRelative } from "../../../utils/format";

interface ComposerProps {
  canReply: boolean;
  /** Fills {name} placeholders in saved replies. */
  contactName: string;
  /** Teammates who can be @mentioned in notes. */
  members: Member[];
  windowOpen: boolean;
  windowClosesAt: string | null;
  onReply: (text: string) => Promise<boolean>;
  onNote: (text: string) => Promise<boolean>;
  onTemplate: (templateId: string) => Promise<boolean>;
}

/** Reply box. Free-form replies only inside Meta's 24-hour customer service window. */
export function Composer({ canReply, contactName, members, windowOpen, windowClosesAt, onReply, onNote, onTemplate }: ComposerProps) {
  const [mode, setMode] = useState<"reply" | "note">(canReply ? "reply" : "note");
  const [text, setText] = useState("");
  const [templateId, setTemplateId] = useState("");
  const [busy, setBusy] = useState(false);
  const [highlight, setHighlight] = useState(0);
  const [pickerOpen, setPickerOpen] = useState(false);
  const textRef = useRef<HTMLTextAreaElement>(null);
  const templates = templatesService.listApproved();
  const replyBlocked = mode === "reply" && !windowOpen;

  // "/shortcut" at the start of a reply opens the saved-reply picker; "@name" at the end of a note opens the mention picker.
  const slash = mode === "reply" ? /^\/([a-z0-9-]*)$/i.exec(text) : null;
  const at = mode === "note" ? /(?:^|\s)@(\p{L}*)$/u.exec(text) : null;
  const slashQuery = slash ? slash[1].toLowerCase() : null;
  const atQuery = at ? at[1].toLowerCase() : null;
  const suggestions = useMemo(() => {
    if (slashQuery !== null) {
      return repliesService
        .listNow()
        .filter((r) => r.shortcut.startsWith(slashQuery) || r.title.toLowerCase().includes(slashQuery))
        .slice(0, 6)
        .map((r) => ({ id: r.id, label: `/${r.shortcut}`, detail: r.title, insert: fillReply(r.text, { name: contactName }) }));
    }
    if (atQuery !== null) {
      const before = text.slice(0, text.length - atQuery.length - 1);
      return members
        .filter((m) => m.name.toLowerCase().split(/\s+/).some((part) => part.startsWith(atQuery)))
        .slice(0, 6)
        .map((m) => ({ id: m.id, label: `@${m.name}`, detail: m.role, insert: `${before}@${m.name.split(/\s+/)[0]} ` }));
    }
    return [];
  }, [slashQuery, atQuery, contactName, members, text]);
  const showPicker = pickerOpen && suggestions.length > 0;

  function choose(index: number) {
    const s = suggestions[index];
    if (!s) return;
    setText(s.insert);
    setPickerOpen(false);
    setHighlight(0);
    textRef.current?.focus();
  }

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
    if (showPicker) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const step = e.key === "ArrowDown" ? 1 : -1;
        setHighlight((h) => (h + step + suggestions.length) % suggestions.length);
        return;
      }
      if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault();
        choose(Math.min(highlight, suggestions.length - 1));
        return;
      }
      if (e.key === "Escape") {
        e.preventDefault();
        setPickerOpen(false);
        return;
      }
    }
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
          {showPicker && (
            <ul className="composer-picker" role="listbox" id="composer-picker" aria-label={slash ? "Saved replies" : "Teammates"}>
              {suggestions.map((s, i) => (
                <li key={s.id} role="option" aria-selected={i === highlight}>
                  <button type="button" tabIndex={-1} onMouseDown={(e) => e.preventDefault()} onClick={() => choose(i)}>
                    <span className="mono">{s.label}</span>
                    <span className="muted-note">{s.detail}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
          <textarea
            ref={textRef}
            role="combobox"
            aria-expanded={showPicker}
            aria-controls="composer-picker"
            aria-autocomplete="list"
            id="composer-text"
            className="field-input field-textarea"
            rows={3}
            placeholder={mode === "reply" ? 'Type a reply, or "/" for saved replies… (Ctrl+Enter to send)' : "Visible to your team only. Type @ to mention a teammate."}
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              setPickerOpen(true);
              setHighlight(0);
            }}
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
