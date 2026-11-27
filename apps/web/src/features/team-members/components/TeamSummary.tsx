import type { TeamSnapshot } from "../../../types/team";

interface TeamSummaryProps {
  data: TeamSnapshot;
}

export function TeamSummary({ data }: TeamSummaryProps) {
  const active = data.members.filter((m) => m.status === "active").length;
  const deactivated = data.members.length - active;
  const pending = data.invitations.filter((i) => i.status === "pending").length;
  const percent = Math.min(100, Math.round((data.seatsUsed / data.seatLimit) * 100));
  const full = data.seatsUsed >= data.seatLimit;

  return (
    <section className="summary-grid" aria-label="Team summary">
      <div className="summary-card summary-seats">
        <div className="summary-label">Seats · {data.planName} plan</div>
        <div className="summary-value">
          {data.seatsUsed}
          <span className="summary-total"> / {data.seatLimit}</span>
        </div>
        <div
          className={`meter${full ? " meter-full" : ""}`}
          role="meter"
          aria-label="Seats used"
          aria-valuemin={0}
          aria-valuemax={data.seatLimit}
          aria-valuenow={data.seatsUsed}
        >
          <span style={{ width: `${percent}%` }} />
        </div>
        <p className="summary-note">
          {full
            ? "All seats are in use. Revoke an invitation, deactivate a member or upgrade to add more."
            : "Active members and pending invitations each use a seat."}
        </p>
      </div>
      <div className="summary-card">
        <div className="summary-label">Active members</div>
        <div className="summary-value">{active}</div>
      </div>
      <div className="summary-card">
        <div className="summary-label">Pending invitations</div>
        <div className="summary-value">{pending}</div>
      </div>
      <div className="summary-card">
        <div className="summary-label">Deactivated</div>
        <div className="summary-value">{deactivated}</div>
      </div>
    </section>
  );
}
