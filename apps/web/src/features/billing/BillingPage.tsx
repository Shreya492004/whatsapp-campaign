import { useState } from "react";
import { Link } from "react-router";
import { Badge, type BadgeTone } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { DataTable } from "../../components/common/DataTable";
import { EmptyState } from "../../components/common/EmptyState";
import { KV } from "../../components/common/KV";
import { Modal } from "../../components/common/Modal";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { Meter } from "../../components/common/StatCard";
import { useToast } from "../../components/common/Toast";
import { hasPermission } from "../../config/permissions";
import { PRICES_ARE_DRAFT, formatMoney } from "../../config/plans";
import { useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { billingService, overLimitFor } from "../../services/billingService";
import type { BillingCycle, Invoice, PlanDefinition, SubscriptionStatus } from "../../types/billing";
import type { Actor } from "../../types/team";
import { formatDate } from "../../utils/format";
import { CheckoutModal } from "./components/CheckoutModal";
import { CycleToggle, PlanComparison, PlanPrice } from "./components/PlanComparison";
import "./billing.css";

export const SUBSCRIPTION_STATUS: Record<SubscriptionStatus, [BadgeTone, string]> = {
  trial: ["brand", "Trial"],
  active: ["success", "Active"],
  past_due: ["danger", "Past due"],
  suspended: ["danger", "Suspended"],
  cancelled: ["neutral", "Cancelled"],
  expired: ["neutral", "Expired"],
};

export function BillingPage({ actor }: { actor: Actor }) {
  const resource = useResource(() => billingService.snapshot(actor), [actor]);
  const run = useAction();
  const toast = useToast();
  const [cycle, setCycle] = useState<BillingCycle | null>(null);
  const [target, setTarget] = useState<PlanDefinition | null>(null);
  const [invoice, setInvoice] = useState<Invoice | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const canManage = hasPermission(actor.role, "billing:manage");

  if (!hasPermission(actor.role, "billing:view")) {
    return <EmptyState icon="lock" title="Billing is restricted" message="Only the owner and admins can see billing." />;
  }

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "Subscription & Billing"]}
        title="Subscription & Billing"
        description={canManage ? "Your Zenvora plan, usage and invoices." : "View only. The organization owner manages the plan and payments."}
      />
      <ResourceView resource={resource} loadingLabel="Loading billing…">
        {(d) => {
          const [tone, label] = SUBSCRIPTION_STATUS[d.subscription.status];
          const selectedCycle = cycle ?? d.subscription.cycle;
          const failed = d.invoices.find((i) => i.status === "failed");
          return (
            <div className="stack-lg">
              {failed && d.subscription.status === "past_due" && (
                <div className="alert alert-danger">
                  Payment for invoice {failed.number} failed.{" "}
                  {canManage && (
                    <Button size="sm" variant="secondary" onClick={async () => { if (await run(() => billingService.retryPayment(actor), "Payment successful.")) await resource.reload(); }}>
                      Retry payment
                    </Button>
                  )}
                </div>
              )}

              <div className="grid-2">
                <section className="panel stack">
                  <header className="panel-head">
                    <div>
                      <span className="eyebrow">Current plan</span>
                      <h2 className="plan-hero">{d.plan.name}</h2>
                    </div>
                    <Badge tone={tone}>{label}</Badge>
                  </header>
                  <PlanPrice plan={d.plan} cycle={d.subscription.cycle} />
                  <dl className="kv">
                    <KV label="Billing cycle">{d.subscription.cycle === "monthly" ? "Monthly" : "Yearly"}</KV>
                    {d.subscription.trialEndsAt ? (
                      <KV label="Trial ends">{formatDate(d.subscription.trialEndsAt)}</KV>
                    ) : (
                      <KV label={d.subscription.cancelAtPeriodEnd ? "Ends on" : "Renews on"}>{formatDate(d.subscription.currentPeriodEnd)}</KV>
                    )}
                    <KV label="Auto-renew">{d.subscription.cancelAtPeriodEnd ? "Off" : "On"}</KV>
                  </dl>
                  {canManage && (
                    <div className="row">
                      {d.subscription.cancelAtPeriodEnd ? (
                        <Button onClick={async () => { if (await run(() => billingService.setCancelAtPeriodEnd(actor, false), "Auto-renew is back on.")) await resource.reload(); }}>
                          Resume subscription
                        </Button>
                      ) : (
                        <Button
                          variant="ghost"
                          className="btn-text-danger"
                          onClick={() =>
                            setConfirm({
                              title: "Cancel at the end of this period?",
                              message: `You keep full access until ${formatDate(d.subscription.currentPeriodEnd)}. After that, sending stops but your data is kept so you can come back.`,
                              confirmLabel: "Cancel renewal",
                              destructive: true,
                              onConfirm: async () => {
                                if (await run(() => billingService.setCancelAtPeriodEnd(actor, true), "Renewal cancelled.")) await resource.reload();
                              },
                            })
                          }
                        >
                          Cancel subscription
                        </Button>
                      )}
                    </div>
                  )}
                </section>

                <section className="panel stack-sm">
                  <h2 className="panel-title">Usage & quotas</h2>
                  {d.usage.map((u) => (
                    <Meter key={u.key} label={u.label} used={u.unit === "gb" ? Math.round(u.used * 100) / 100 : u.used} limit={u.limit} format={(v) => (u.unit === "gb" ? `${v} GB` : String(v))} />
                  ))}
                  <p className="muted-note">Stored contacts are unlimited with fair-use safeguards. That doesn't include unlimited messages; Meta charges per message.</p>
                </section>
              </div>

              <section className="stack">
                <div className="panel-bar">
                  <h2 className="panel-title">Compare plans</h2>
                  <CycleToggle cycle={selectedCycle} onChange={setCycle} />
                </div>
                {PRICES_ARE_DRAFT && <p className="muted-note">Draft pricing: final prices, currency and taxes are still being decided.</p>}
                <PlanComparison
                  plans={d.plans}
                  cycle={selectedCycle}
                  currentId={d.plan.id}
                  renderAction={(p) =>
                    !canManage ? null : p.id === d.plan.id && selectedCycle === d.subscription.cycle ? (
                      <span className="muted-note">Your plan</span>
                    ) : !p.price ? (
                      <Link className="btn btn-secondary btn-sm" to="/contact">
                        Contact sales
                      </Link>
                    ) : (
                      <Button size="sm" variant={p.displayOrder > d.plan.displayOrder ? "primary" : "secondary"} onClick={() => setTarget(p)}>
                        {p.id === d.plan.id ? `Switch to ${selectedCycle}` : p.displayOrder > d.plan.displayOrder ? "Upgrade" : "Downgrade"}
                      </Button>
                    )
                  }
                />
              </section>

              <section className="stack">
                <h2 className="panel-title">Payment history</h2>
                <DataTable<Invoice>
                  caption="Invoices"
                  rows={d.invoices}
                  rowKey={(i) => i.id}
                  columns={[
                    { key: "num", header: "Invoice", render: (i) => <span className="mono">{i.number}</span> },
                    { key: "date", header: "Date", render: (i) => formatDate(i.date) },
                    { key: "desc", header: "Description", render: (i) => i.description },
                    { key: "amt", header: "Amount", render: (i) => formatMoney(i.amount) },
                    { key: "status", header: "Status", render: (i) => <Badge tone={i.status === "paid" ? "success" : i.status === "failed" ? "danger" : "neutral"}>{i.status === "paid" ? "Paid" : i.status === "failed" ? "Failed" : "Refunded"}</Badge> },
                    { key: "view", header: <span className="visually-hidden">View</span>, className: "col-actions", render: (i) => <Button size="sm" variant="ghost" onClick={() => setInvoice(i)}>View</Button> },
                  ]}
                />
              </section>

              <div className="guide-note">
                <p>
                  <strong>Zenvora fees and Meta charges are separate.</strong> Your Zenvora subscription pays for the platform and plan features. WhatsApp conversation and message charges are billed by Meta to the payment method on your WhatsApp Business Account.
                </p>
              </div>

              <CheckoutModal
                target={target}
                current={d.plan}
                cycle={selectedCycle}
                overLimit={target ? overLimitFor(target) : []}
                onClose={() => setTarget(null)}
                onPay={async (outcome) => {
                  if (!target) return;
                  try {
                    await billingService.changePlan(actor, target.id, selectedCycle, outcome);
                    toast(`You're now on ${target.name}.`);
                  } finally {
                    await resource.reload();
                  }
                }}
              />
            </div>
          );
        }}
      </ResourceView>

      <Modal open={invoice !== null} title={invoice ? `Invoice ${invoice.number}` : ""} onClose={() => setInvoice(null)}>
        {invoice && (
          <dl className="kv">
            <KV label="Date">{formatDate(invoice.date)}</KV>
            <KV label="Description">{invoice.description}</KV>
            <KV label="Amount">{formatMoney(invoice.amount)}</KV>
            <KV label="Status">{invoice.status}</KV>
            <KV label="Note">Taxes and a downloadable PDF are added when the payment gateway is chosen.</KV>
          </dl>
        )}
      </Modal>
      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}
