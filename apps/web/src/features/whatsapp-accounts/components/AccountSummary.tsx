import type { WhatsAppSnapshot } from "../../../types/whatsapp";

interface AccountSummaryProps {
  data: WhatsAppSnapshot;
}

export function AccountSummary({ data }: AccountSummaryProps) {
  const used = data.accounts.length;
  const full = used >= data.accountLimit;
  const percent = Math.min(100, Math.round((used / data.accountLimit) * 100));
  const working = data.accounts.filter((a) => a.status === "connected").length;
  const attention = data.accounts.filter((a) => a.status === "error").length;
  const defaultAccount = data.accounts.find((a) => a.isDefault);

  return (
    <section className="summary-grid" aria-label="WhatsApp accounts summary">
      <div className="summary-card">
        <div className="summary-label">Accounts · {data.planName} plan</div>
        <div className="summary-value">
          {used}
          <span className="summary-total"> / {data.accountLimit}</span>
        </div>
        <div
          className={`meter${full ? " meter-full" : ""}`}
          role="meter"
          aria-label="WhatsApp accounts used"
          aria-valuemin={0}
          aria-valuemax={data.accountLimit}
          aria-valuenow={used}
        >
          <span style={{ width: `${percent}%` }} />
        </div>
        <p className="summary-note">
          {full
            ? "Account limit reached. Disconnect a number or upgrade to connect another."
            : `You can connect ${data.accountLimit - used} more number${data.accountLimit - used === 1 ? "" : "s"}.`}
        </p>
      </div>
      <div className="summary-card">
        <div className="summary-label">Working</div>
        <div className="summary-value">{working}</div>
      </div>
      <div className="summary-card">
        <div className="summary-label">Need attention</div>
        <div className={`summary-value${attention ? " summary-value-danger" : ""}`}>{attention}</div>
      </div>
      <div className="summary-card">
        <div className="summary-label">Default sender</div>
        <div className="summary-text">{defaultAccount ? defaultAccount.displayName : "Not set"}</div>
      </div>
    </section>
  );
}
