import { useState } from "react";
import { Button } from "../../../components/common/Button";
import { Modal } from "../../../components/common/Modal";
import { formatMoney } from "../../../config/plans";
import { errorMessage } from "../../../hooks/useAction";
import type { BillingCycle, PlanDefinition } from "../../../types/billing";

interface CheckoutModalProps {
  target: PlanDefinition | null;
  current: PlanDefinition;
  cycle: BillingCycle;
  overLimit: string[];
  onClose: () => void;
  onPay: (outcome: "success" | "failure") => Promise<void>;
}

/**
 * Demo stand-in for the payment provider's hosted checkout. Card details are
 * never collected by Zenvora; the backend applies the plan only after it
 * verifies the provider's signed webhook.
 */
export function CheckoutModal({ target, current, cycle, overLimit, onClose, onPay }: CheckoutModalProps) {
  const [busy, setBusy] = useState<"success" | "failure" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const downgrade = target ? target.displayOrder < current.displayOrder : false;

  async function pay(outcome: "success" | "failure") {
    setBusy(outcome);
    setError(null);
    try {
      await onPay(outcome);
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(null);
    }
  }

  return (
    <Modal
      open={target !== null}
      title={target ? `${downgrade ? "Downgrade" : "Upgrade"} to ${target.name}` : ""}
      description={target?.price ? `${formatMoney(target.price[cycle])} billed ${cycle}. Meta messaging charges are billed separately by Meta.` : undefined}
      onClose={() => !busy && onClose()}
    >
      {target && (
        <div className="form">
          {downgrade && overLimit.length > 0 && (
            <div className="alert alert-warning">
              <strong>You're above {target.name}'s limits.</strong> Nothing is deleted, but you won't be able to add more until you're under:
              <ul className="error-list">
                {overLimit.map((o) => (
                  <li key={o}>{o}</li>
                ))}
              </ul>
            </div>
          )}
          <div className="checkout-box">
            <span className="demo-tag">Demo payment provider</span>
            <p className="step-copy">
              In production you'd be redirected to the payment provider's secure page. Zenvora never sees your card details. Choose an outcome to simulate the provider's verified webhook:
            </p>
          </div>
          {error && (
            <p className="alert alert-danger" role="alert">
              {error}
            </p>
          )}
          <div className="modal-footer">
            <Button variant="ghost" onClick={onClose} disabled={busy !== null}>
              Cancel
            </Button>
            <Button onClick={() => pay("failure")} loading={busy === "failure"} disabled={busy !== null}>
              Simulate failed payment
            </Button>
            <Button variant="primary" onClick={() => pay("success")} loading={busy === "success"} disabled={busy !== null} data-autofocus>
              Simulate successful payment
            </Button>
          </div>
        </div>
      )}
    </Modal>
  );
}
