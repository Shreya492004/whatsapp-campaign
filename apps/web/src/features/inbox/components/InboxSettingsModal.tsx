import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { Checkbox, TextAreaField, TextField } from "../../../components/common/Fields";
import { Modal } from "../../../components/common/Modal";
import { useToast } from "../../../components/common/Toast";
import { errorMessage } from "../../../hooks/useAction";
import { DEFAULT_REPLY_TARGET_MINUTES, inboxService } from "../../../services/inboxService";
import type { InboxSettings } from "../../../types/inbox";
import type { Actor } from "../../../types/team";

interface InboxSettingsModalProps {
  actor: Actor;
  open: boolean;
  settings: Required<InboxSettings>;
  onClose: () => void;
  onSaved: () => Promise<void>;
}

export function InboxSettingsModal(props: InboxSettingsModalProps) {
  return (
    <Modal open={props.open} title="Inbox settings" description="These apply to everyone in this business." onClose={props.onClose}>
      {/* Mounted only while open, so it starts from the saved values each time. */}
      {props.open && <SettingsForm {...props} />}
    </Modal>
  );
}

function SettingsForm({ actor, settings, onClose, onSaved }: InboxSettingsModalProps) {
  const toast = useToast();
  const [mask, setMask] = useState(settings.maskPhonesForAgents);
  const [useTarget, setUseTarget] = useState(settings.replyTargetMinutes !== null);
  const [minutes, setMinutes] = useState(String(settings.replyTargetMinutes ?? DEFAULT_REPLY_TARGET_MINUTES));
  const [rating, setRating] = useState(settings.ratingEnabled);
  const [question, setQuestion] = useState(settings.ratingQuestion);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await inboxService.saveSettings(actor, {
        maskPhonesForAgents: mask,
        replyTargetMinutes: useTarget ? Number(minutes) : null,
        ratingEnabled: rating,
        // A hidden question keeps its saved text.
        ratingQuestion: rating ? question : settings.ratingQuestion,
      });
      toast("Inbox settings saved.");
      await onSaved();
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="form" onSubmit={submit} noValidate>
      <Checkbox label="Hide phone numbers from agents" description="Owners and admins still see them." checked={mask} onChange={setMask} />
      <Checkbox label="Set a reply target" description="Chats waiting longer are marked overdue." checked={useTarget} onChange={setUseTarget} />
      {useTarget && (
        <TextField label="Reply to customers within (minutes)" type="number" min={1} max={10080} step={1} value={minutes} onChange={(e) => setMinutes(e.target.value)} hint="Counted around the clock; business hours aren't considered." />
      )}
      <Checkbox label="Ask for a satisfaction rating" description="Sent when a chat is resolved, while the 24-hour reply window is open." checked={rating} onChange={setRating} />
      {rating && <TextAreaField label="Rating question" rows={3} maxLength={500} value={question} onChange={(e) => setQuestion(e.target.value)} />}
      {error && (
        <p className="alert alert-danger" role="alert">
          {error}
        </p>
      )}
      <div className="modal-footer">
        <Button variant="ghost" onClick={onClose} disabled={saving}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={saving}>
          Save settings
        </Button>
      </div>
    </form>
  );
}
