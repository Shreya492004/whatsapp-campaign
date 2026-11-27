import { useState, type FormEvent, type ReactNode } from "react";
import { Button } from "../../../components/common/Button";
import { TextAreaField } from "../../../components/common/Fields";
import { Modal } from "../../../components/common/Modal";
import { errorMessage } from "../../../hooks/useAction";

export interface ReasonRequest {
  title: string;
  description: string;
  confirmLabel: string;
  destructive?: boolean;
  /** Extra inputs (e.g. a new limit) rendered above the reason. */
  extra?: ReactNode;
  onConfirm: (reason: string) => Promise<void>;
}

/** Every sensitive Super Admin action requires a written reason for the audit log. */
export function ReasonModal({ request, onClose }: { request: ReasonRequest | null; onClose: () => void }) {
  return (
    <Modal open={request !== null} title={request?.title ?? ""} description={request?.description} onClose={onClose}>
      {request && <ReasonForm request={request} onClose={onClose} />}
    </Modal>
  );
}

function ReasonForm({ request, onClose }: { request: ReasonRequest; onClose: () => void }) {
  const [reason, setReason] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await request.onConfirm(reason);
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="form" onSubmit={submit} noValidate>
      {request.extra}
      <TextAreaField label="Reason (stored in the audit log)" rows={3} value={reason} onChange={(e) => setReason(e.target.value)} data-autofocus />
      {error && (
        <p className="alert alert-danger" role="alert">
          {error}
        </p>
      )}
      <div className="modal-footer">
        <Button variant="ghost" onClick={onClose} disabled={busy}>
          Cancel
        </Button>
        <Button type="submit" variant={request.destructive ? "danger" : "primary"} loading={busy}>
          {request.confirmLabel}
        </Button>
      </div>
    </form>
  );
}
