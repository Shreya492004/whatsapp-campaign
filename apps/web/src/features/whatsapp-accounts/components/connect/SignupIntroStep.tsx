import { Button } from "../../../../components/common/Button";
import { Icon } from "../../../../components/icons/Icon";
import type { WhatsAppAccount } from "../../../../types/whatsapp";

interface SignupIntroStepProps {
  reconnectAccount: WhatsAppAccount | null;
  onCancel: () => void;
  onContinue: () => void;
}

export function SignupIntroStep({ reconnectAccount, onCancel, onContinue }: SignupIntroStepProps) {
  return (
    <div className="form">
      {reconnectAccount ? (
        <p className="step-copy">
          Meta will ask you to sign in and approve Zenvora's access to{" "}
          <strong>{reconnectAccount.displayName}</strong> ({reconnectAccount.phoneNumber}) again.
          Your contacts, templates and history are kept.
        </p>
      ) : (
        <ul className="checklist checklist-compact">
          <li>
            <span className="checklist-icon" aria-hidden="true">
              <Icon name="check" className="btn-icon" />
            </span>
            <span>Admin access to your Meta Business portfolio</span>
          </li>
          <li>
            <span className="checklist-icon" aria-hidden="true">
              <Icon name="check" className="btn-icon" />
            </span>
            <span>A phone number that can receive an SMS or voice call and isn't active in the WhatsApp app</span>
          </li>
          <li>
            <span className="checklist-icon" aria-hidden="true">
              <Icon name="check" className="btn-icon" />
            </span>
            <span>A display name that matches your business</span>
          </li>
        </ul>
      )}

      <div className="guide-note">
        <Icon name="shield" className="btn-icon" />
        <p>
          You sign in on Meta's own window. Zenvora never sees or stores your Meta password.
        </p>
      </div>

      <div className="modal-footer">
        <Button variant="ghost" onClick={onCancel}>
          Cancel
        </Button>
        <Button variant="primary" onClick={onContinue} data-autofocus>
          Continue with Meta
        </Button>
      </div>
    </div>
  );
}
