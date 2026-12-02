import { useState } from "react";
import { Badge, type BadgeTone } from "../../../components/common/Badge";
import { Switch } from "../../../components/common/Fields";
import type { CampaignOverview as Overview } from "../../../services/campaignsService";
import type { QualityRating } from "../../../types/whatsapp";

const QUALITY: Record<QualityRating, [BadgeTone, string]> = {
  high: ["success", "High"],
  medium: ["warning", "Medium"],
  low: ["danger", "Low"],
  unknown: ["neutral", "Not rated yet"],
};

/** Illustrative numbers for a workspace that hasn't sent anything yet. */
const SAMPLE: Overview = {
  empty: false,
  funnel: { sent: 600, delivered: 588, read: 482, replied: 227, failed: 12, queued: 2, sending: 1 },
  limit: { used: 957, cap: 2000, label: "2K business-initiated / 24h", accountName: "Sample number" },
  quality: "high",
  consecutiveDays: 4,
};

/** Campaign health for the last 7 days: Meta's daily limit, quality rating and the delivery funnel. */
export function CampaignOverview({ data }: { data: Overview }) {
  const [sample, setSample] = useState(data.empty);
  const d = sample ? SAMPLE : data;
  const limitPercent = d.limit?.cap ? Math.min(100, Math.round((d.limit.used / d.limit.cap) * 100)) : 0;
  const steps: [string, number, string][] = [
    ["Sent", d.funnel.sent, "Accepted by WhatsApp"],
    ["Delivered", d.funnel.delivered, "Reached the phone"],
    ["Read", d.funnel.read, "Opened by the customer"],
    ["Replied", d.funnel.replied, "Customer answered"],
    ["Failed", d.funnel.failed, "Not delivered"],
    ["Queued", d.funnel.queued, "Waiting to send"],
  ];

  return (
    <section className="panel campaign-overview" aria-label="Campaign overview">
      <div className="panel-bar">
        <div>
          <h2 className="panel-title">Overview · last 7 days</h2>
          {sample && <p className="muted-note">Showing sample data so you can see how this looks. Turn it off to see your real numbers.</p>}
        </div>
        <div className="inline-switch">
          <Switch label="Preview with sample data" checked={sample} onChange={setSample} />
          <span className="muted-note">Preview with sample data</span>
        </div>
      </div>

      <div className="overview-tiles">
        <div className="overview-tile">
          <span className="summary-label">Daily Meta messaging limit</span>
          {d.limit ? (
            <>
              <span className="summary-value">
                {d.limit.used.toLocaleString()}
                <span className="overview-of"> / {d.limit.cap === null ? "unlimited" : d.limit.cap.toLocaleString()} unique contacts</span>
              </span>
              {d.limit.cap !== null && (
                <div className={`meter${limitPercent >= 90 ? " meter-full" : ""}`} role="meter" aria-label="Daily messaging limit used" aria-valuemin={0} aria-valuemax={d.limit.cap} aria-valuenow={d.limit.used}>
                  <span style={{ width: `${limitPercent}%` }} />
                </div>
              )}
              <span className="muted-note">
                {d.limit.accountName} · rolling 24 hours. Meta raises the limit as you message more contacts with good quality.
              </span>
            </>
          ) : (
            <span className="muted-note">Connect a WhatsApp number to see its limit.</span>
          )}
        </div>
        <div className="overview-tile">
          <span className="summary-label">Messaging quality</span>
          {d.quality ? <Badge tone={QUALITY[d.quality][0]}>{QUALITY[d.quality][1]}</Badge> : <span className="muted-note">No number connected</span>}
          <span className="muted-note">Based on how customers responded in the last 7 days. Blocks and reports lower it.</span>
        </div>
        <div className="overview-tile">
          <span className="summary-label">Consecutive days of messaging</span>
          <span className="summary-value">{d.consecutiveDays}</span>
          <span className="muted-note">Steady sending over several days helps Meta raise your limit.</span>
        </div>
      </div>

      <ol className="funnel" aria-label="Delivery funnel">
        {steps.map(([label, value, hint]) => (
          <li key={label} className={label === "Failed" && value > 0 ? "is-bad" : undefined} title={hint}>
            <span className="funnel-value">{value.toLocaleString()}</span>
            <span className="funnel-label">{label}</span>
            {d.funnel.sent > 0 && label !== "Sent" && label !== "Queued" && <span className="funnel-rate">{Math.round((value / d.funnel.sent) * 100)}%</span>}
          </li>
        ))}
        <li title="Campaigns sending right now">
          <span className="funnel-value">{d.funnel.sending}</span>
          <span className="funnel-label">Sending now</span>
        </li>
      </ol>
    </section>
  );
}
