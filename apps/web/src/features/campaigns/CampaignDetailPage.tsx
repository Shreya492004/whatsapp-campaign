import { useMemo, useState } from "react";
import { Link, useParams } from "react-router";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { DataTable } from "../../components/common/DataTable";
import { PageHeader } from "../../components/common/PageHeader";
import { Pagination, paginate } from "../../components/common/Pagination";
import { ResourceView } from "../../components/common/ResourceView";
import { StatCard } from "../../components/common/StatCard";
import { hasPermission } from "../../config/permissions";
import { useAction } from "../../hooks/useAction";
import { usePolling, useResource } from "../../hooks/useResource";
import { campaignsService } from "../../services/campaignsService";
import { workspace } from "../../services/workspace";
import type { CampaignRecipient, RecipientStatus } from "../../types/campaigns";
import type { Actor } from "../../types/team";
import { downloadFile, toCsv } from "../../utils/csv";
import { formatDateTime } from "../../utils/time";
import { CAMPAIGN_STATUS, RECIPIENT_STATUS, describeAudience, percent } from "./campaignMeta";
import "./campaigns.css";

const PAGE_SIZE = 12;

export function CampaignDetailPage({ actor }: { actor: Actor }) {
  const { campaignId = "" } = useParams();
  const resource = useResource(() => campaignsService.get(actor, campaignId), [actor, campaignId]);
  const run = useAction();
  const [filter, setFilter] = useState<RecipientStatus | "all">("all");
  const [page, setPage] = useState(1);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const canManage = hasPermission(actor.role, "campaigns:manage");
  usePolling(resource.reload, resource.data?.campaign.status === "processing", 1500);

  const recipients = useMemo(
    () => (resource.data?.recipients ?? []).filter((r) => filter === "all" || r.status === filter),
    [resource.data, filter],
  );

  return (
    <div className="module-page">
      <ResourceView resource={resource} loadingLabel="Loading campaign…">
        {({ campaign: c }) => {
          const [tone, label] = CAMPAIGN_STATUS[c.status];
          const template = workspace().templates.find((t) => t.id === c.templateId);
          const account = workspace().accounts.find((a) => a.id === c.accountId);
          const done = c.stats.total - c.stats.queued;
          const act = (action: "pause" | "resume" | "cancel", msg: string) => run(() => campaignsService.setStatus(actor, c.id, action), msg).then(() => resource.reload());

          return (
            <>
              <PageHeader
                breadcrumbs={["Workspace", "Campaigns", c.name]}
                title={c.name}
                description={`${describeAudience(c.audience, workspace().tags, workspace().segments)} · ${template?.name ?? "deleted template"} · ${account?.displayName ?? "—"}`}
                actions={
                  <>
                    <Link className="btn btn-ghost btn-md" to="/app/campaigns">
                      All campaigns
                    </Link>
                    {canManage && c.status === "processing" && (
                      <Button icon="pause" onClick={() => act("pause", "Campaign paused.")}>
                        Pause
                      </Button>
                    )}
                    {canManage && c.status === "paused" && (
                      <Button icon="play" onClick={() => act("resume", "Campaign resumed.")}>
                        Resume
                      </Button>
                    )}
                    {canManage && ["scheduled", "processing", "paused"].includes(c.status) && (
                      <Button
                        variant="danger"
                        onClick={() =>
                          setConfirm({
                            title: `Cancel "${c.name}"?`,
                            message: "Messages not yet sent are dropped. Messages already sent can't be recalled.",
                            confirmLabel: "Cancel campaign",
                            destructive: true,
                            onConfirm: async () => {
                              await act("cancel", "Campaign cancelled.");
                            },
                          })
                        }
                      >
                        Cancel campaign
                      </Button>
                    )}
                  </>
                }
              />

              <p className="status-line">
                <Badge tone={tone}>{label}</Badge>
                {c.status === "scheduled" && c.scheduledAt && (
                  <span>
                    Sends {formatDateTime(c.scheduledAt)} <span className="muted-note">({c.timezone})</span>
                  </span>
                )}
                {c.startedAt && <span className="muted-note">Started {formatDateTime(c.startedAt)} by {c.createdBy}</span>}
              </p>

              {(c.status === "processing" || c.status === "paused") && (
                <div className="progress-block">
                  <div className="usage-head">
                    <span>
                      {done} of {c.stats.total} processed
                    </span>
                    <span>{percent(done, c.stats.total)}</span>
                  </div>
                  <div className="meter" role="progressbar" aria-valuemin={0} aria-valuemax={c.stats.total} aria-valuenow={done} aria-label="Sending progress">
                    <span style={{ width: percent(done, c.stats.total) }} />
                  </div>
                </div>
              )}

              <section className="summary-grid summary-grid-5" aria-label="Delivery summary">
                <StatCard label="Recipients" value={c.stats.total} note={`${c.stats.excluded} excluded (opted out / no consent)`} />
                <StatCard label="Sent" value={c.stats.sent} note={percent(c.stats.sent, c.stats.total)} />
                <StatCard label="Delivered" value={c.stats.delivered} note={percent(c.stats.delivered, c.stats.total)} />
                <StatCard label="Read" value={c.stats.read} note={percent(c.stats.read, c.stats.total)} />
                <StatCard label="Replied" value={c.stats.replied} note={percent(c.stats.replied, c.stats.total)} />
                <StatCard label="Failed" value={c.stats.failed} tone={c.stats.failed ? "danger" : "default"} note={percent(c.stats.failed, c.stats.total)} />
              </section>
              <p className="muted-note">Statuses come from Meta's delivery webhooks. "Read" means the message was opened; it doesn't confirm a purchase or reply.</p>

              {resource.data && resource.data.recipients.length > 0 && (
                <section className="stack">
                  <div className="panel-bar">
                    <h2 className="panel-title">Recipients</h2>
                    <div className="row">
                      <select className="field-select" aria-label="Filter recipients" value={filter} onChange={(e) => { setFilter(e.target.value as typeof filter); setPage(1); }}>
                        <option value="all">All statuses</option>
                        {Object.entries(RECIPIENT_STATUS).map(([k, [, l]]) => (
                          <option key={k} value={k}>
                            {l}
                          </option>
                        ))}
                      </select>
                      <Button
                        icon="download"
                        onClick={() =>
                          downloadFile(
                            `${c.name.replace(/\W+/g, "-").toLowerCase()}-recipients.csv`,
                            toCsv(["name", "phone", "status", "error", "updated_at"], recipients.map((r) => [r.name, r.phone, r.status, r.error ?? "", r.updatedAt])),
                          )
                        }
                      >
                        Export
                      </Button>
                    </div>
                  </div>
                  <DataTable<CampaignRecipient>
                    caption="Recipients"
                    rows={paginate(recipients, page, PAGE_SIZE)}
                    rowKey={(r) => r.contactId}
                    columns={[
                      { key: "name", header: "Contact", render: (r) => <span className="member-name">{r.name}</span> },
                      { key: "phone", header: "Phone", render: (r) => r.phone },
                      {
                        key: "status",
                        header: "Status",
                        render: (r) => {
                          const [t, l] = RECIPIENT_STATUS[r.status];
                          return <Badge tone={t}>{l}</Badge>;
                        },
                      },
                      { key: "error", header: "Details", render: (r) => (r.error ? <span className="text-danger cell-note">{r.error}</span> : <span className="muted-note">—</span>) },
                      { key: "updated", header: "Updated", render: (r) => (r.status === "queued" ? "—" : formatDateTime(r.updatedAt)) },
                    ]}
                  />
                  <Pagination page={page} pageSize={PAGE_SIZE} total={recipients.length} onChange={setPage} />
                </section>
              )}
            </>
          );
        }}
      </ResourceView>
      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}
