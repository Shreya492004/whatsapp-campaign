import { useState } from "react";
import { Button } from "./Button";
import { Modal } from "./Modal";

export interface ConfirmRequest {
  title: string;
  message: string;
  confirmLabel: string;
  destructive?: boolean;
  onConfirm: () => Promise<void>;
}

interface ConfirmDialogProps {
  request: ConfirmRequest | null;
  onClose: () => void;
}

/** Confirmation step for destructive actions. Closes only once the action settles. */
export function ConfirmDialog({ request, onClose }: ConfirmDialogProps) {
  const [busy, setBusy] = useState(false);

  async function confirm() {
    if (!request) return;
    setBusy(true);
    try {
      await request.onConfirm();
    } finally {
      setBusy(false);
      onClose();
    }
  }

  return (
    <Modal
      open={request !== null}
      title={request?.title ?? ""}
      description={request?.message}
      onClose={() => !busy && onClose()}
      footer={
        <>
          <Button variant="ghost" onClick={onClose} disabled={busy}>
            Cancel
          </Button>
          <Button
            variant={request?.destructive ? "danger" : "primary"}
            onClick={confirm}
            loading={busy}
          >
            {request?.confirmLabel}
          </Button>
        </>
      }
    />
  );
}
