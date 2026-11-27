import { useEffect, useState, type FormEvent } from "react";
import { Button } from "../../../../components/common/Button";
import { isValidPhone } from "../../../../services/whatsappService";
import type { SignupResult, WhatsAppAccount } from "../../../../types/whatsapp";

interface MetaAuthorizeStepProps {
  reconnectAccount: WhatsAppAccount | null;
  onBack: () => void;
  onAuthorize: (result: SignupResult) => Promise<void>;
}

/**
 * Demo stand-in for Meta's Embedded Signup pop-up. In production this step
 * calls FB.login({ config_id, response_type: "code", extras: { setup: {} } })
 * and waits for Meta's WA_EMBEDDED_SIGNUP message; the customer picks or
 * creates their business, WABA and number inside Meta's own window.
 */
export function MetaAuthorizeStep({ reconnectAccount, onBack, onAuthorize }: MetaAuthorizeStepProps) {
  const [launching, setLaunching] = useState(true);
  const [businessName, setBusinessName] = useState(reconnectAccount?.businessName ?? "");
  const [displayName, setDisplayName] = useState(reconnectAccount?.displayName ?? "");
  const [phoneNumber, setPhoneNumber] = useState(reconnectAccount?.phoneNumber ?? "");
  const [touched, setTouched] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [serverError, setServerError] = useState<string | null>(null);

  useEffect(() => {
    const timer = setTimeout(() => setLaunching(false), 900);
    return () => clearTimeout(timer);
  }, []);

  const errors = {
    businessName: businessName.trim() ? null : "Enter the business name.",
    displayName:
      displayName.trim().length >= 3 ? null : "Display name needs at least 3 characters.",
    phoneNumber: isValidPhone(phoneNumber)
      ? null
      : "Enter the number with country code, like +91 98765 43210.",
  };
  const invalid = Object.values(errors).some(Boolean);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setTouched(true);
    if (invalid) return;
    setSubmitting(true);
    setServerError(null);
    try {
      await onAuthorize({ businessName, displayName, phoneNumber });
    } catch (err) {
      setServerError(err instanceof Error ? err.message : "Meta authorization failed.");
      setSubmitting(false);
    }
  }

  if (launching) {
    return (
      <p className="loading" role="status">
        Opening Meta's secure window…
      </p>
    );
  }

  return (
    <form className="form" onSubmit={submit} noValidate>
      <div className="meta-window">
        <div className="meta-window-bar">
          <span className="meta-dot" aria-hidden="true" />
          business.facebook.com · Embedded Signup
          <span className="demo-tag">Demo simulation</span>
        </div>

        {reconnectAccount ? (
          <p className="step-copy">
            Approve Zenvora's access to <strong>{reconnectAccount.displayName}</strong> (
            {reconnectAccount.phoneNumber}) in {reconnectAccount.businessName}.
          </p>
        ) : (
          <div className="form">
            <label className="field">
              <span className="field-label">Business portfolio</span>
              <input
                className="field-input"
                value={businessName}
                data-autofocus
                aria-invalid={touched && errors.businessName ? true : undefined}
                onChange={(event) => setBusinessName(event.target.value)}
              />
              <span className="field-error">{touched ? errors.businessName : null}</span>
            </label>
            <label className="field">
              <span className="field-label">WhatsApp display name</span>
              <input
                className="field-input"
                value={displayName}
                aria-invalid={touched && errors.displayName ? true : undefined}
                onChange={(event) => setDisplayName(event.target.value)}
              />
              <span className="field-error">{touched ? errors.displayName : null}</span>
            </label>
            <label className="field">
              <span className="field-label">Phone number</span>
              <input
                className="field-input"
                type="tel"
                placeholder="+91 98765 43210"
                value={phoneNumber}
                aria-invalid={touched && errors.phoneNumber ? true : undefined}
                onChange={(event) => setPhoneNumber(event.target.value)}
              />
              <span className="field-error">{touched ? errors.phoneNumber : null}</span>
            </label>
          </div>
        )}
      </div>

      {serverError && (
        <p className="alert alert-danger" role="alert">
          {serverError}
        </p>
      )}

      <div className="modal-footer">
        <Button variant="ghost" onClick={onBack} disabled={submitting}>
          Back
        </Button>
        <Button
          type="submit"
          variant="primary"
          loading={submitting}
          data-autofocus={reconnectAccount ? true : undefined}
        >
          Authorize Zenvora
        </Button>
      </div>
    </form>
  );
}
