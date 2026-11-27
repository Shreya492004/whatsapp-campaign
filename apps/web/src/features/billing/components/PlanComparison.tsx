import type { ReactNode } from "react";
import { formatLimit, formatMoney } from "../../../config/plans";
import type { BillingCycle, PlanDefinition, PlanId } from "../../../types/billing";

interface PlanComparisonProps {
  plans: PlanDefinition[];
  cycle: BillingCycle;
  currentId?: PlanId;
  /** Shown on the public pricing page as links; in billing as buttons. */
  renderAction: (plan: PlanDefinition) => ReactNode;
}

export const LIMIT_ROWS: { key: keyof PlanDefinition["limits"]; label: string; unit?: string }[] = [
  { key: "whatsappAccounts", label: "WhatsApp accounts" },
  { key: "teamMembers", label: "Team members" },
  { key: "customFields", label: "Custom fields" },
  { key: "tags", label: "Tags" },
  { key: "segments", label: "Saved segments" },
  { key: "storageGb", label: "File storage", unit: " GB" },
  { key: "workflows", label: "Automation workflows" },
];

const FEATURE_ROWS: { label: string; get: (p: PlanDefinition) => string }[] = [
  { label: "Stored contacts", get: (p) => (p.id === "enterprise" ? "Custom / fair use" : "Unlimited*") },
  { label: "Campaign allowance", get: (p) => p.features.campaignAllowance },
  { label: "Campaign scheduling", get: (p) => (p.features.campaignScheduling ? "Yes" : "No") },
  { label: "Team Inbox", get: (p) => p.features.teamInbox },
  { label: "Analytics", get: (p) => p.features.analytics },
  { label: "CSV export", get: (p) => (p.features.csvExport === "full" ? "Yes" : "Limited") },
  { label: "API access", get: (p) => p.features.apiAccess },
  { label: "Support", get: (p) => p.features.support },
];

export function PlanPrice({ plan, cycle }: { plan: PlanDefinition; cycle: BillingCycle }) {
  if (!plan.price) return <span className="plan-price">Custom</span>;
  return (
    <span className="plan-price">
      {formatMoney(plan.price[cycle])}
      <span className="plan-period">/{cycle === "monthly" ? "month" : "year"}</span>
    </span>
  );
}

export function PlanComparison({ plans, cycle, currentId, renderAction }: PlanComparisonProps) {
  return (
    <div className="table-wrap">
      <table className="data-table plan-table">
        <caption className="visually-hidden">Plan comparison</caption>
        <thead>
          <tr>
            <th scope="col">
              <span className="visually-hidden">Feature</span>
            </th>
            {plans.map((p) => (
              <th key={p.id} scope="col" className={p.id === currentId ? "is-current" : undefined}>
                <span className="plan-name">{p.name}</span>
                <PlanPrice plan={p} cycle={cycle} />
                {p.id === currentId && <span className="plan-current">Current plan</span>}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {LIMIT_ROWS.map((row) => (
            <tr key={row.key}>
              <th scope="row">{row.label}</th>
              {plans.map((p) => (
                <td key={p.id} className={p.id === currentId ? "is-current" : undefined}>
                  {formatLimit(p.limits[row.key], row.unit)}
                </td>
              ))}
            </tr>
          ))}
          {FEATURE_ROWS.map((row) => (
            <tr key={row.label}>
              <th scope="row">{row.label}</th>
              {plans.map((p) => (
                <td key={p.id} className={p.id === currentId ? "is-current" : undefined}>
                  {row.get(p)}
                </td>
              ))}
            </tr>
          ))}
          <tr>
            <th scope="row">
              <span className="visually-hidden">Choose</span>
            </th>
            {plans.map((p) => (
              <td key={p.id} className={p.id === currentId ? "is-current" : undefined}>
                {renderAction(p)}
              </td>
            ))}
          </tr>
        </tbody>
      </table>
    </div>
  );
}

export function CycleToggle({ cycle, onChange }: { cycle: BillingCycle; onChange: (c: BillingCycle) => void }) {
  return (
    <div className="segmented" role="radiogroup" aria-label="Billing cycle">
      {(["monthly", "yearly"] as const).map((c) => (
        <button key={c} type="button" role="radio" aria-checked={cycle === c} onClick={() => onChange(c)}>
          {c === "monthly" ? "Monthly" : "Yearly · 2 months free"}
        </button>
      ))}
    </div>
  );
}

