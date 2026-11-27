import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { Icon } from "../../../components/icons/Icon";
import type { WhatsAppAccount } from "../../../types/whatsapp";
import { formatDate, formatRelative } from "../../../utils/format";
import { ConnectionBadge, QualityBadge, VerificationBadge } from "./AccountBadges";

interface AccountCardProps {
  account: WhatsAppAccount;
  canConnect: boolean;
  canDisconnect: boolean;
  onReconnect: (account: WhatsAppAccount) => void;
  onSetDefault: (account: WhatsAppAccount) => void;
  onDisconnect: (account: WhatsAppAccount) => void;
}

export function AccountCard({
  account,
  canConnect,
  canDisconnect,
  onReconnect,
  onSetDefault,
  onDisconnect,
}: AccountCardProps) {
  const broken = account.status === "error";

  return (
    <article className={`account-card${broken ? " account-card-error" : ""}`} aria-label={account.displayName}>
      <header className="account-head">
        <span className="account-logo" aria-hidden="true">
          <Icon name="phone" />
        </span>
        <div className="account-identity">
          <h2 className="account-title">
            {account.displayName}
            {account.isDefault && (
              <Badge tone="brand">
                <Icon name="star" className="badge-icon" />
                Default
              </Badge>
            )}
          </h2>
          <p className="account-phone">{account.phoneNumber}</p>
        </div>
        <ConnectionBadge status={account.status} />
      </header>

      {account.error && (
        <div className="alert alert-danger account-alert" role="alert">
          <strong>{account.error.message}</strong> {account.error.hint}
          <span className="account-error-code">Meta error {account.error.code}</span>
        </div>
      )}

      <dl className="account-details">
        <div>
          <dt>Business</dt>
          <dd>{account.businessName}</dd>
        </div>
        <div>
          <dt>Verification</dt>
          <dd>
            <VerificationBadge status={account.verification} />
          </dd>
        </div>
        <div>
          <dt>Quality rating</dt>
          <dd>
            <QualityBadge rating={account.quality} />
          </dd>
        </div>
        <div>
          <dt>Messaging limit</dt>
          <dd>{account.messagingLimit}</dd>
        </div>
        <div>
          <dt title="WhatsApp Business Account ID">WABA ID</dt>
          <dd className="mono">{account.wabaId}</dd>
        </div>
        <div>
          <dt>Phone number ID</dt>
          <dd className="mono">{account.phoneNumberId}</dd>
        </div>
        <div>
          <dt>Last webhook event</dt>
          <dd>{account.lastWebhookAt ? formatRelative(account.lastWebhookAt) : "None yet"}</dd>
        </div>
        <div>
          <dt>Connected</dt>
          <dd>
            {formatDate(account.connectedAt)} by {account.connectedBy}
          </dd>
        </div>
      </dl>

      {(canConnect || canDisconnect) && (
        <footer className="account-footer">
          {canDisconnect && (
            <Button size="sm" variant="ghost" className="btn-text-danger" onClick={() => onDisconnect(account)}>
              Disconnect
            </Button>
          )}
          {canConnect && !broken && !account.isDefault && (
            <Button size="sm" variant="secondary" onClick={() => onSetDefault(account)}>
              Make default
            </Button>
          )}
          {canConnect && broken && (
            <Button size="sm" variant="primary" onClick={() => onReconnect(account)}>
              Reconnect with Meta
            </Button>
          )}
        </footer>
      )}
    </article>
  );
}
