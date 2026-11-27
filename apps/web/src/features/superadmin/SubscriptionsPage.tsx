import { Badge } from "../../components/common/Badge";
import { DataTable } from "../../components/common/DataTable";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { formatMoney } from "../../config/plans";
import { useResource } from "../../hooks/useResource";
import { superAdminService } from "../../services/superAdminService";
import type { PaymentEvent } from "../../types/superAdmin";
import type { Organization } from "../../types/superAdmin";
import { capitalize, formatDate } from "../../utils/format";
import { formatDateTime } from "../../utils/time";
import { SUBSCRIPTION_STATUS } from "../billing/BillingPage";

const EVENT_LABEL: Record<PaymentEvent["type"], string> = {
  "payment.succeeded": "Payment succeeded",
  "payment.failed": "Payment failed",
  "subscription.renewed": "Renewed",
  "refund.issued": "Refund issued",
};

export function SubscriptionsPage() {
  const orgs = useResource(() => superAdminService.organizations(), []);
  const events = useResource(() => superAdminService.paymentEvents(), []);

  return (
    <div className="module-page stack-lg">
      <PageHeader breadcrumbs={["Super Admin", "Subscriptions"]} title="Subscriptions" description="Subscription states and payment provider events. Unverified events never change entitlements." />
      <section className="stack">
        <h2 className="panel-title">Subscriptions</h2>
        <ResourceView resource={orgs}>
          {(list) => (
            <DataTable<Organization>
              caption="Subscriptions"
              rows={list}
              rowKey={(o) => o.id}
              columns={[
                { key: "org", header: "Organization", render: (o) => <span className="member-name">{o.name}</span> },
                { key: "plan", header: "Plan", render: (o) => capitalize(o.planId) },
                { key: "status", header: "Status", render: (o) => <Badge tone={SUBSCRIPTION_STATUS[o.status][0]}>{SUBSCRIPTION_STATUS[o.status][1]}</Badge> },
                { key: "since", header: "Customer since", render: (o) => formatDate(o.createdAt) },
              ]}
            />
          )}
        </ResourceView>
      </section>
      <section className="stack">
        <h2 className="panel-title">Payment events</h2>
        <ResourceView resource={events}>
          {(list) => (
            <DataTable<PaymentEvent>
              caption="Payment events"
              rows={list}
              rowKey={(e) => e.id}
              columns={[
                { key: "at", header: "Received", render: (e) => formatDateTime(e.at) },
                { key: "org", header: "Organization", render: (e) => e.orgName },
                { key: "type", header: "Event", render: (e) => <Badge tone={e.type === "payment.failed" ? "danger" : e.type === "refund.issued" ? "neutral" : "success"}>{EVENT_LABEL[e.type]}</Badge> },
                { key: "amount", header: "Amount", render: (e) => formatMoney(e.amount) },
                {
                  key: "verified",
                  header: "Signature",
                  render: (e) => (e.verified ? <Badge tone="success">Verified</Badge> : <Badge tone="warning">Awaiting verification</Badge>),
                },
              ]}
            />
          )}
        </ResourceView>
      </section>
    </div>
  );
}
