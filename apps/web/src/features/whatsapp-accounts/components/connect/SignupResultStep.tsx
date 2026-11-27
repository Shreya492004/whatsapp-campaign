import { Button } from "../../../../components/common/Button";
import { Icon } from "../../../../components/icons/Icon";
import type { WhatsAppAccount } from "../../../../types/whatsapp";

interface SignupResultStepProps {
  account: WhatsAppAccount;
  onDone: () => void;
}

export function SignupResultStep({ account, onDone }: SignupResultStepProps) {
  return (
    <div className="form">
      <div className="result-hero">
        <span className="result-icon" aria-hidden="true">
          <Icon name="check" />
        </span>
        <div>
          <p className="result-title">{account.displayName}</p>
          <p className="account-phone">{account.phoneNumber}</p>
        </div>
      </div>

      <ul className="checklist checklist-compact">
        <li>
          <span className="checklist-icon" aria-hidden="true">
            <Icon name="check" className="btn-icon" />
          </span>
          <span>Access approved in Meta and stored securely on Zenvora's servers</span>
        </li>
        <li>
          <span className="checklist-icon" aria-hidden="true">
            <Icon name="check" className="btn-icon" />
          </span>
          <span>Webhooks subscribed, so delivery and reply events reach Zenvora</span>
        </li>
        {account.isDefault && (
          <li>
            <span className="checklist-icon" aria-hidden="true">
              <Icon name="check" className="btn-icon" />
            </span>
            <span>Set as the default sending account</span>
          </li>
        )}
      </ul>

      {account.verification !== "verified" && (
        <p className="alert alert-warning">
          This business isn't verified with Meta yet, so the number starts at{" "}
          {account.messagingLimit}. Verify your business in Meta Business Settings to raise it.
        </p>
      )}

      <div className="modal-footer">
        <Button variant="primary" onClick={onDone} data-autofocus>
          Done
        </Button>
      </div>
    </div>
  );
}
