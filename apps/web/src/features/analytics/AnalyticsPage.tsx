import { useState } from "react";
import { Link } from "react-router";
import { BarChart } from "../../components/charts/BarChart";
import { Button } from "../../components/common/Button";
import { DataTable } from "../../components/common/DataTable";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { StatCard } from "../../components/common/StatCard";
import { useToast } from "../../components/common/Toast";
import { hasPermission } from "../../config/permissions";
import { useResource } from "../../hooks/useResource";
import { analyticsOptions, analyticsService, type AnalyticsFilters, type AnalyticsReport, type CampaignRow } from "../../services/analyticsService";
import { currentPlan } from "../../services/serviceUtils";
import type { Actor } from "../../types/team";
import { downloadFile, toCsv } from "../../utils/csv";
import { formatDuration } from "../../utils/time";
import { percent } from "../campaigns/campaignMeta";

const shortDate = (iso: string) => new Date(iso).toLocaleDateString(undefined, { day: "numeric", month: "short" });

export function AnalyticsPage({ actor }: { actor: Actor }) {
  const toast = useToast();
  const [filters, setFilters] = useState<AnalyticsFilters>({ days: 30, accountId: "all", campaignId: "all" });
  const resource = useResource(() => analyticsService.report(actor, filters), [actor, filters]);
  const title = actor.role === "marketer" ? "Campaign Analytics" : "Analytics & Reports";

  if (!hasPermission(actor.role, "analytics:view")) {
    return <EmptyState icon="lock" title="Analytics is restricted" message="Your role can't view reports." />;
  }

  function exportCsv(report: AnalyticsReport) {
    const csv = toCsv(
      ["date", "sent", "delivered", "read", "failed"],
      report.daily.map((d) => [d.date, d.sent, d.delivered, d.read, d.failed]),
    );
    downloadFile(`zenvora-messages-${filters.days}d.csv`, csv);
    toast("Report exported.");
  }

  const tickEvery = filters.days === 7 ? 1 : filters.days === 30 ? 5 : 15;

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", title]}
        title={title}
        description="Message outcomes from Meta's delivery webhooks, contact growth and team workload."
        actions={
          resource.data && (
            <Button icon="download" onClick={() => exportCsv(resource.data!)}>
              Export CSV
            </Button>
          )
        }
      />

      <div className="toolbar" role="group" aria-label="Report filters">
        <div className="segmented" role="radiogroup" aria-label="Date range">
          {([7, 30, 90] as const).map((d) => (
            <button key={d} type="button" role="radio" aria-checked={filters.days === d} onClick={() => setFilters({ ...filters, days: d })}>
              Last {d} days
            </button>
          ))}
        </div>
        <select className="field-select" aria-label="WhatsApp account" value={filters.accountId} onChange={(e) => setFilters({ ...filters, accountId: e.target.value })}>
          <option value="all">All accounts</option>
          {analyticsOptions().accounts.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name}
            </option>
          ))}
        </select>
        <select className="field-select" aria-label="Campaign" value={filters.campaignId} onChange={(e) => setFilters({ ...filters, campaignId: e.target.value })}>
          <option value="all">All campaigns</option>
          {analyticsOptions().campaigns.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
        </select>
      </div>

      <ResourceView resource={resource} loadingLabel="Building report…">
        {(r) => (
          <div className="stack-lg">
            <section className="summary-grid" aria-label="Message totals">
              <StatCard label="Sent" value={r.totals.sent} note="Accepted and sent by Meta" />
              <StatCard label="Delivered" value={r.totals.delivered} note={`${percent(r.totals.delivered, r.totals.sent)} of sent`} />
              <StatCard label="Read" value={r.totals.read} note={`${percent(r.totals.read, r.totals.delivered)} of delivered`} />
              <StatCard label="Failed" value={r.totals.failed} tone={r.totals.failed ? "danger" : "default"} note="See campaign details for reasons" />
            </section>

            <section className="panel">
              <BarChart
                title={`Messages delivered per day, last ${filters.days} days`}
                data={r.daily.map((d) => ({ label: shortDate(d.date), tick: shortDate(d.date), value: d.delivered }))}
                tickEvery={tickEvery}
              />
            </section>

            <section className="stack">
              <h2 className="panel-title">Campaign performance</h2>
              {r.campaigns.length === 0 ? (
                <p className="muted-note">No campaigns sent in this period.</p>
              ) : (
                <DataTable<CampaignRow>
                  caption="Campaign performance"
                  rows={r.campaigns}
                  rowKey={(c) => c.id}
                  columns={[
                    { key: "name", header: "Campaign", render: (c) => <Link className="member-name" to={`/app/campaigns/${c.id}`}>{c.name}</Link> },
                    { key: "date", header: "Sent", render: (c) => (c.startedAt ? shortDate(c.startedAt) : "—") },
                    { key: "rcpt", header: "Recipients", render: (c) => c.recipients },
                    { key: "del", header: "Delivered", render: (c) => `${c.delivered} (${percent(c.delivered, c.recipients)})` },
                    { key: "read", header: "Read", render: (c) => `${c.read} (${percent(c.read, c.recipients)})` },
                    { key: "fail", header: "Failed", render: (c) => c.failed },
                    { key: "excl", header: "Excluded", render: (c) => c.excluded },
                  ]}
                />
              )}
            </section>

            <div className="grid-2">
              <section className="panel">
                <BarChart title="New contacts per week" data={r.contactGrowth.map((w) => ({ label: `Week to ${shortDate(w.date)}`, tick: shortDate(w.date), value: w.added }))} />
                <p className="muted-note">
                  {r.newContacts} added and {r.optOuts} opted out in this period.
                </p>
              </section>
              {r.agents ? (
                <section className="panel stack-sm">
                  <h2 className="chart-title">Agent workload</h2>
                  <div className="table-wrap">
                    <table className="data-table">
                      <thead>
                        <tr>
                          <th scope="col">Agent</th>
                          <th scope="col">Open</th>
                          <th scope="col">Resolved</th>
                          <th scope="col">Avg. first response</th>
                          <th scope="col">Within target</th>
                          <th scope="col">Rating</th>
                        </tr>
                      </thead>
                      <tbody>
                        {r.agents.map((a) => (
                          <tr key={a.memberId}>
                            <td>{a.name}</td>
                            <td>{a.open}</td>
                            <td>{a.resolved}</td>
                            <td>{a.avgFirstResponseMs !== null ? formatDuration(a.avgFirstResponseMs) : "—"}</td>
                            <td>{a.withinTargetPercent !== null ? `${a.withinTargetPercent}%` : "—"}</td>
                            <td>{a.avgRating !== null ? `${a.avgRating} / 5 (${a.ratingCount})` : "—"}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </section>
              ) : (
                <div />
              )}
            </div>

            <p className="muted-note">
              A read receipt shows the message was opened. It doesn't prove a purchase or conversion. Reporting history on the {currentPlan().name} plan: {currentPlan().features.analytics.toLowerCase()}.
            </p>
          </div>
        )}
      </ResourceView>
    </div>
  );
}
