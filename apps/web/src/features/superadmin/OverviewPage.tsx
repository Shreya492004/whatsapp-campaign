import { Link } from "react-router";
import { Badge } from "../../components/common/Badge";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { StatCard } from "../../components/common/StatCard";
import { formatMoney } from "../../config/plans";
import { useResource } from "../../hooks/useResource";
import { superAdminService } from "../../services/superAdminService";
import type { SubscriptionStatus } from "../../types/billing";
import { formatDate } from "../../utils/format";
import { SUBSCRIPTION_STATUS } from "../billing/BillingPage";

export function OverviewPage() {
  const resource = useResource(() => superAdminService.overview(), []);
  return (
    <div className="module-page">
      <PageHeader breadcrumbs={["Super Admin", "Platform Overview"]} title="Platform Overview" description="Tenants, subscriptions, verified payments and platform health." />
      <ResourceView resource={resource}>
        {(o) => (
          <div className="stack-lg">
            <section className="summary-grid" aria-label="Platform totals">
              <StatCard label="Organizations" value={o.orgs} note={`${o.byStatus.active} active · ${o.byStatus.trial} on trial`} />
              <StatCard label="Verified revenue, 30 days" value={formatMoney(o.verifiedRevenue30d)} note="Only webhook-verified payments" />
              <StatCard label="Failed payments, 30 days" value={o.failedPayments30d} tone={o.failedPayments30d ? "danger" : "default"} />
              <StatCard label="Open incidents" value={o.openIncidents} tone={o.openIncidents ? "danger" : "default"} note={<Link to="/super/health">View health</Link>} />
            </section>

            <div className="grid-2">
              <section className="panel stack-sm">
                <h2 className="panel-title">Subscriptions by status</h2>
                <ul className="item-list">
                  {(Object.keys(o.byStatus) as SubscriptionStatus[]).map((s) => (
                    <li key={s}>
                      <Badge tone={SUBSCRIPTION_STATUS[s][0]}>{SUBSCRIPTION_STATUS[s][1]}</Badge>
                      <strong>{o.byStatus[s]}</strong>
                    </li>
                  ))}
                </ul>
              </section>
              <section className="panel stack-sm">
                <h2 className="panel-title">Queues</h2>
                <ul className="item-list">
                  {o.queue.map((q) => (
                    <li key={q.name}>
                      <span className="mono">{q.name}</span>
                      <span className="muted-note">
                        {q.waiting} waiting · {q.failed} failed
                      </span>
                    </li>
                  ))}
                </ul>
              </section>
            </div>

            <section className="panel stack-sm">
              <div className="panel-bar">
                <h2 className="panel-title">Recent registrations</h2>
                <Link to="/super/organizations">All organizations</Link>
              </div>
              <ul className="item-list">
                {o.recentSignups.map((org) => (
                  <li key={org.id}>
                    <span>
                      <span className="member-name">{org.name}</span> <span className="muted-note">· {formatDate(org.createdAt)}</span>
                    </span>
                    <Badge tone={SUBSCRIPTION_STATUS[org.status][0]}>{SUBSCRIPTION_STATUS[org.status][1]}</Badge>
                  </li>
                ))}
              </ul>
            </section>
          </div>
        )}
      </ResourceView>
    </div>
  );
}
