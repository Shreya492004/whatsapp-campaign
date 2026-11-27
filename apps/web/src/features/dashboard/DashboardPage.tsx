import { Link } from "react-router";
import { ActivityLog } from "../../components/common/ActivityLog";
import { Badge } from "../../components/common/Badge";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { Meter, StatCard } from "../../components/common/StatCard";
import { Icon } from "../../components/icons/Icon";
import { hasPermission } from "../../config/permissions";
import { useResource } from "../../hooks/useResource";
import { dashboardService } from "../../services/dashboardService";
import { ROLE_LABELS } from "../../types/roles";
import type { Actor } from "../../types/team";
import { formatDate, formatRelative } from "../../utils/format";
import { formatDuration } from "../../utils/time";
import { SUBSCRIPTION_STATUS } from "../billing/BillingPage";
import { CAMPAIGN_STATUS, percent } from "../campaigns/campaignMeta";
import { OnboardingChecklist } from "./components/OnboardingChecklist";
import "./dashboard.css";

const TITLES: Record<Actor["role"], string> = {
  owner: "Dashboard",
  admin: "Dashboard",
  marketer: "Marketing Dashboard",
  agent: "Agent Dashboard",
  viewer: "Dashboard",
};

/** Aggregates real module data, filtered by role (plan §6.11). Built after the modules. */
export function DashboardPage({ actor }: { actor: Actor }) {
  const resource = useResource(() => dashboardService.overview(actor), [actor]);
  const first = actor.name.split(" ")[0];

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={[`${ROLE_LABELS[actor.role]} workspace`]}
        title={TITLES[actor.role]}
        description={`Welcome back, ${first}. Here's what's happening${actor.role === "viewer" ? " (view only)" : ""}.`}
      />
      <ResourceView resource={resource} loadingLabel="Loading dashboard…">
        {(d) => (
          <div className="stack-lg">
            {d.onboarding && <OnboardingChecklist steps={d.onboarding} />}
            {d.alerts.length > 0 && (
              <ul className="alert-list" aria-label="Important alerts">
                {d.alerts.map((a) => (
                  <li key={a.text} className={`alert alert-${a.tone === "info" ? "warning" : a.tone}`}>
                    <Icon name="alert" className="btn-icon" />
                    <span>{a.text}</span>
                    <Link to={a.link}>Review</Link>
                  </li>
                ))}
              </ul>
            )}

            {d.myInbox && (
              <section className="summary-grid summary-grid-5" aria-label="Your inbox">
                <StatCard label="Open" value={d.myInbox.open} />
                <StatCard label="Pending" value={d.myInbox.pending} />
                <StatCard label="Resolved today" value={d.myInbox.resolvedToday} />
                <StatCard label="Unassigned to pick up" value={d.myInbox.unassigned} />
                <StatCard label="Avg. first response" value={d.myInbox.avgFirstResponseMs !== null ? formatDuration(d.myInbox.avgFirstResponseMs) : "—"} />
              </section>
            )}

            {(d.accounts || d.contacts || d.campaignsThisMonth !== null) && (
              <section className="summary-grid" aria-label="Key numbers">
                {d.accounts && <StatCard label="WhatsApp accounts" value={`${d.accounts.connected}/${d.accounts.total}`} note="connected" tone={d.accounts.connected < d.accounts.total ? "danger" : "default"} />}
                {d.contacts && <StatCard label="Contacts" value={d.contacts.total} note={`${d.contacts.optedIn} opted in`} />}
                {d.campaignsThisMonth !== null && <StatCard label="Campaigns this month" value={d.campaignsThisMonth} />}
                {d.automation && <StatCard label="Active automations" value={`${d.automation.active}/${d.automation.total}`} />}
                {d.templates && !d.automation && <StatCard label="Approved templates" value={d.templates.approved} note={`${d.templates.pending} in review · ${d.templates.rejected} rejected/paused`} />}
              </section>
            )}

            {d.messages && (
              <section className="panel">
                <h2 className="panel-title">Messages, last 30 days</h2>
                <div className="funnel">
                  <div>
                    <span className="funnel-value">{d.messages.sent}</span>
                    <span className="muted-note">Sent</span>
                  </div>
                  <div>
                    <span className="funnel-value">{d.messages.delivered}</span>
                    <span className="muted-note">Delivered · {percent(d.messages.delivered, d.messages.sent)}</span>
                  </div>
                  <div>
                    <span className="funnel-value">{d.messages.read}</span>
                    <span className="muted-note">Read · {percent(d.messages.read, d.messages.delivered)}</span>
                  </div>
                  <div>
                    <span className={`funnel-value${d.messages.failed ? " text-danger" : ""}`}>{d.messages.failed}</span>
                    <span className="muted-note">Failed</span>
                  </div>
                </div>
              </section>
            )}

            <div className="dashboard-grid">
              {d.recentCampaigns && (
                <section className="panel">
                  <div className="panel-bar">
                    <h2 className="panel-title">Recent campaigns</h2>
                    <Link to="/app/campaigns">View all</Link>
                  </div>
                  <ul className="item-list">
                    {d.recentCampaigns.map((c) => {
                      const [tone, label] = CAMPAIGN_STATUS[c.status];
                      return (
                        <li key={c.id}>
                          <span>
                            <Link className="member-name" to={`/app/campaigns/${c.id}`}>
                              {c.name}
                            </Link>
                            <span className="muted-note"> · {c.stats.total ? `${percent(c.stats.delivered, c.stats.total)} delivered` : formatRelative(c.createdAt)}</span>
                          </span>
                          <Badge tone={tone}>{label}</Badge>
                        </li>
                      );
                    })}
                  </ul>
                </section>
              )}

              {d.recentConversations && (
                <section className="panel">
                  <div className="panel-bar">
                    <h2 className="panel-title">{actor.role === "agent" ? "Your open conversations" : "Recent conversations"}</h2>
                    <Link to="/app/inbox">Open inbox</Link>
                  </div>
                  {d.recentConversations.length === 0 ? (
                    <p className="muted-note">No open conversations.</p>
                  ) : (
                    <ul className="item-list">
                      {d.recentConversations.map((c) => (
                        <li key={c.id}>
                          <Link className="conv-link" to={`/app/inbox?c=${c.id}`}>
                            <span className="member-name">{c.name}</span>
                            <span className="muted-note conv-snippet">{c.preview}</span>
                          </Link>
                          <span className="muted-note">{formatRelative(c.at)}</span>
                        </li>
                      ))}
                    </ul>
                  )}
                </section>
              )}

              {d.templates && hasPermission(actor.role, "templates:view") && d.automation && (
                <section className="panel">
                  <div className="panel-bar">
                    <h2 className="panel-title">Templates</h2>
                    <Link to="/app/templates">Manage</Link>
                  </div>
                  <div className="funnel funnel-3">
                    <div>
                      <span className="funnel-value">{d.templates.approved}</span>
                      <span className="muted-note">Approved</span>
                    </div>
                    <div>
                      <span className="funnel-value">{d.templates.pending}</span>
                      <span className="muted-note">In review</span>
                    </div>
                    <div>
                      <span className="funnel-value">{d.templates.rejected}</span>
                      <span className="muted-note">Rejected or paused</span>
                    </div>
                  </div>
                </section>
              )}

              {d.plan && (
                <section className="panel stack-sm">
                  <div className="panel-bar">
                    <h2 className="panel-title">
                      {d.plan.name} plan <Badge tone={SUBSCRIPTION_STATUS[d.plan.status as keyof typeof SUBSCRIPTION_STATUS][0]}>{SUBSCRIPTION_STATUS[d.plan.status as keyof typeof SUBSCRIPTION_STATUS][1]}</Badge>
                    </h2>
                    <Link to="/app/billing">Billing</Link>
                  </div>
                  <p className="muted-note">Renews {formatDate(d.plan.renews)}</p>
                  {d.plan.usage
                    .filter((u) => ["teamMembers", "whatsappAccounts", "storageGb", "workflows"].includes(u.key))
                    .map((u) => (
                      <Meter key={u.key} label={u.label} used={u.unit === "gb" ? Math.round(u.used * 100) / 100 : u.used} limit={u.limit} format={(v) => (u.unit === "gb" ? `${v} GB` : String(v))} />
                    ))}
                </section>
              )}

              {d.teamActivity && (
                <section className="panel">
                  <div className="panel-bar">
                    <h2 className="panel-title">Team activity</h2>
                    <Link to="/app/settings">Activity logs</Link>
                  </div>
                  <ActivityLog entries={d.teamActivity} />
                </section>
              )}
            </div>
          </div>
        )}
      </ResourceView>
    </div>
  );
}
