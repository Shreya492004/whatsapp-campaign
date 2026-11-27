import { BarChart } from "../../components/charts/BarChart";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { StatCard } from "../../components/common/StatCard";
import { useResource } from "../../hooks/useResource";
import { inboxService } from "../../services/inboxService";
import { delay } from "../../services/serviceUtils";
import { db } from "../../services/store";
import type { Actor } from "../../types/team";
import { DAY, formatDuration } from "../../utils/time";

/** An agent's own workload and response metrics, from recorded inbox data only. */
export function PerformancePage({ actor }: { actor: Actor }) {
  const resource = useResource(async () => {
    await delay();
    const stats = inboxService.workload([actor.id])[0];
    const days = Array.from({ length: 14 }, (_, i) => {
      const date = new Date(Date.now() - (13 - i) * DAY).toISOString().slice(0, 10);
      return {
        label: new Date(date).toLocaleDateString(undefined, { day: "numeric", month: "short" }),
        tick: new Date(date).toLocaleDateString(undefined, { day: "numeric" }),
        value: db.messages.filter((m) => m.direction === "out" && m.author === actor.name && m.at.startsWith(date)).length,
      };
    });
    return { stats, days };
  }, [actor]);

  return (
    <div className="module-page">
      <PageHeader breadcrumbs={["Workspace", "My Performance"]} title="My Performance" description="Your conversation workload and response times." />
      <ResourceView resource={resource}>
        {({ stats, days }) => (
          <div className="stack">
            <section className="summary-grid" aria-label="Your stats">
              <StatCard label="Assigned to you" value={stats?.assigned ?? 0} />
              <StatCard label="Open now" value={stats?.open ?? 0} />
              <StatCard label="Resolved" value={stats?.resolved ?? 0} />
              <StatCard label="Avg. first response" value={stats?.avgFirstResponseMs != null ? formatDuration(stats.avgFirstResponseMs) : "—"} />
            </section>
            <section className="panel">
              <BarChart title="Replies you sent per day, last 14 days" data={days} tickEvery={2} />
            </section>
            <p className="muted-note">First response time is measured from the customer's message to your first reply.</p>
          </div>
        )}
      </ResourceView>
    </div>
  );
}
