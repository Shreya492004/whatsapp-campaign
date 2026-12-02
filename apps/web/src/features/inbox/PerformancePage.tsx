import { BarChart } from "../../components/charts/BarChart";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { StatCard } from "../../components/common/StatCard";
import { useResource } from "../../hooks/useResource";
import { inboxService } from "../../services/inboxService";
import type { Actor } from "../../types/team";
import { DAY, formatDuration } from "../../utils/time";

const ratingNote = (count: number) => (count === 0 ? "No ratings yet" : `From ${count} rating${count === 1 ? "" : "s"}`);

/** An agent's own workload and response metrics, from recorded inbox data only. */
export function PerformancePage({ actor }: { actor: Actor }) {
  const resource = useResource(async () => {
    const [rows, activity] = await Promise.all([inboxService.workload([actor.id]), inboxService.myActivity()]);
    const stats = rows[0];
    const days = Array.from({ length: 14 }, (_, i) => {
      const date = new Date(Date.now() - (13 - i) * DAY).toISOString().slice(0, 10);
      return {
        label: new Date(date).toLocaleDateString(undefined, { day: "numeric", month: "short" }),
        tick: new Date(date).toLocaleDateString(undefined, { day: "numeric" }),
        value: activity.find((d) => d.date === date)?.sent ?? 0,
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
              <StatCard label="First replies within target" value={stats?.withinTargetPercent != null ? `${stats.withinTargetPercent}%` : "—"} />
              <StatCard label="Customer rating" value={stats?.avgRating != null ? `${stats.avgRating} / 5` : "—"} note={ratingNote(stats?.ratingCount ?? 0)} />
            </section>
            <section className="panel">
              <BarChart title="Replies you sent per day, last 14 days" data={days} tickEvery={2} />
            </section>
            <p className="muted-note">First response time is measured from the customer's first unanswered message to your first reply. Chats waiting past the target count as missed.</p>
          </div>
        )}
      </ResourceView>
    </div>
  );
}
