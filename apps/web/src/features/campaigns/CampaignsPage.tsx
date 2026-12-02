import { useMemo, useState } from "react";
import { Link, useNavigate } from "react-router";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { DataTable } from "../../components/common/DataTable";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { Tabs } from "../../components/common/Tabs";
import { hasPermission } from "../../config/permissions";
import { usePolling, useResource } from "../../hooks/useResource";
import { campaignsService } from "../../services/campaignsService";
import { currentPlan } from "../../services/serviceUtils";
import { CampaignOverview } from "./components/CampaignOverview";
import { CampaignPlanner } from "./components/CampaignPlanner";
import { workspace } from "../../services/workspace";
import type { Campaign, CampaignStatus } from "../../types/campaigns";
import type { Actor } from "../../types/team";
import { formatDateTime } from "../../utils/time";
import { CAMPAIGN_STATUS, describeAudience, percent } from "./campaignMeta";
import "./campaigns.css";

type View = "all" | "active" | "drafts" | "history" | "planner";

const VIEW_FILTER: Record<View, (s: CampaignStatus) => boolean> = {
  all: () => true,
  active: (s) => s === "scheduled" || s === "processing" || s === "paused",
  drafts: (s) => s === "draft",
  history: (s) => s === "completed" || s === "failed" || s === "cancelled",
  planner: () => false,
};

export function CampaignsPage({ actor }: { actor: Actor }) {
  const navigate = useNavigate();
  const resource = useResource(() => campaignsService.list(actor), [actor]);
  const overview = useResource(() => campaignsService.overview(actor), [actor]);
  const [view, setView] = useState<View>("all");
  const canManage = hasPermission(actor.role, "campaigns:manage");
  const sending = !!resource.data?.some((c) => c.status === "processing");
  usePolling(resource.reload, sending);
  usePolling(overview.reload, sending, 4000);

  const rows = useMemo(() => (resource.data ?? []).filter((c) => VIEW_FILTER[view](c.status)), [resource.data, view]);

  if (!hasPermission(actor.role, "campaigns:view")) {
    return <EmptyState icon="lock" title="Campaigns are restricted" message="Your role can't view campaigns." />;
  }

  const templateName = (id: string) => workspace().templates.find((t) => t.id === id)?.name ?? "—";
  const count = (v: View) => resource.data?.filter((c) => VIEW_FILTER[v](c.status)).length;

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "Campaigns"]}
        title="Campaigns"
        description="Send an approved template to a group of opted-in contacts, now or on a schedule."
        actions={
          canManage && (
            <Button variant="primary" icon="plus" onClick={() => navigate("/app/campaigns/new")}>
              New campaign
            </Button>
          )
        }
      />
      {overview.data && <CampaignOverview data={overview.data} />}
      <Tabs
        label="Campaign views"
        active={view}
        onChange={setView}
        tabs={[
          { id: "all", label: "All", count: count("all") },
          { id: "active", label: "Scheduled & sending", count: count("active") },
          { id: "drafts", label: "Drafts", count: count("drafts") },
          { id: "history", label: "History", count: count("history") },
          { id: "planner", label: "Planner" },
        ]}
      />
      <section className="tab-panel" role="tabpanel" id={`panel-${view}`} aria-labelledby={`tab-${view}`}>
        <ResourceView resource={resource} loadingLabel="Loading campaigns…">
          {() =>
            view === "planner" ? (
              <CampaignPlanner items={campaignsService.plannerItems()} canSchedule={canManage && currentPlan().features.campaignScheduling} />
            ) : rows.length === 0 ? (
              <EmptyState icon="send" title="No campaigns here" message={canManage ? "Create a campaign to message an audience with an approved template." : "Nothing to show yet."} />
            ) : (
              <DataTable<Campaign>
                caption="Campaigns"
                rows={rows}
                rowKey={(c) => c.id}
                onRowClick={(c) => navigate(c.status === "draft" && canManage ? `/app/campaigns/new?draft=${c.id}` : `/app/campaigns/${c.id}`)}
                columns={[
                  {
                    key: "name",
                    header: "Campaign",
                    render: (c) => (
                      <div>
                        <Link className="member-name" to={`/app/campaigns/${c.id}`} onClick={(e) => e.stopPropagation()}>
                          {c.name}
                        </Link>
                        <div className="member-email">{describeAudience(c.audience, workspace().tags, workspace().segments)}</div>
                      </div>
                    ),
                  },
                  { key: "template", header: "Template", render: (c) => <span className="mono">{templateName(c.templateId)}</span> },
                  {
                    key: "status",
                    header: "Status",
                    render: (c) => {
                      const [tone, label] = CAMPAIGN_STATUS[c.status];
                      return <Badge tone={tone}>{label}</Badge>;
                    },
                  },
                  {
                    key: "when",
                    header: "When",
                    render: (c) =>
                      c.status === "scheduled" && c.scheduledAt
                        ? `${formatDateTime(c.scheduledAt)} (${c.timezone})`
                        : c.startedAt
                          ? formatDateTime(c.startedAt)
                          : "—",
                  },
                  { key: "recipients", header: "Recipients", render: (c) => (c.stats.total ? c.stats.total : "—") },
                  { key: "delivered", header: "Delivered", render: (c) => percent(c.stats.delivered, c.stats.total) },
                  { key: "read", header: "Read", render: (c) => percent(c.stats.read, c.stats.total) },
                ]}
              />
            )
          }
        </ResourceView>
      </section>
    </div>
  );
}
