import { useState } from "react";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { DataTable } from "../../components/common/DataTable";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { superAdminService } from "../../services/superAdminService";
import type { SupportSession } from "../../types/superAdmin";
import { formatDateTime } from "../../utils/time";
import { ReasonModal, type ReasonRequest } from "./components/ReasonModal";

/** Least-privilege, time-limited, audited support access — never a hidden backdoor (plan §8). */
export function SupportPage() {
  const sessions = useResource(() => superAdminService.supportSessions(), []);
  const orgs = useResource(() => superAdminService.organizations(), []);
  const run = useAction();
  const [orgId, setOrgId] = useState("");
  const [request, setRequest] = useState<ReasonRequest | null>(null);
  const active = (s: SupportSession) => !s.endedAt && new Date(s.expiresAt).getTime() > Date.now();

  return (
    <div className="module-page">
      <PageHeader breadcrumbs={["Super Admin", "Support Access"]} title="Support Access" description="Read-only access to a tenant for one hour, with a reason. Every session is logged." />
      <section className="panel inline-form support-start">
        <label className="visually-hidden" htmlFor="support-org">
          Organization
        </label>
        <select id="support-org" className="field-select" value={orgId} onChange={(e) => setOrgId(e.target.value)}>
          <option value="">Choose an organization…</option>
          {orgs.data?.map((o) => (
            <option key={o.id} value={o.id}>
              {o.name}
            </option>
          ))}
        </select>
        <Button
          variant="primary"
          disabled={!orgId}
          onClick={() =>
            setRequest({
              title: "Start support access",
              description: "Read-only for one hour. Include the ticket number.",
              confirmLabel: "Start access",
              onConfirm: async (reason) => {
                await superAdminService.startSupport(orgId, reason);
                await sessions.reload();
              },
            })
          }
        >
          Start read-only access
        </Button>
      </section>
      <ResourceView resource={sessions}>
        {(list) => (
          <DataTable<SupportSession>
            caption="Support sessions"
            rows={list}
            rowKey={(s) => s.id}
            columns={[
              { key: "org", header: "Organization", render: (s) => <span className="member-name">{s.orgName}</span> },
              { key: "staff", header: "Staff", render: (s) => s.staff },
              { key: "reason", header: "Reason", render: (s) => <span className="cell-note">{s.reason}</span> },
              { key: "start", header: "Started", render: (s) => formatDateTime(s.startedAt) },
              { key: "state", header: "Status", render: (s) => (active(s) ? <Badge tone="warning">Active · read-only</Badge> : <Badge>Ended</Badge>) },
              {
                key: "end",
                header: <span className="visually-hidden">End</span>,
                className: "col-actions",
                render: (s) =>
                  active(s) && (
                    <Button size="sm" variant="ghost" onClick={async () => { if (await run(() => superAdminService.endSupport(s.id), "Access ended.")) await sessions.reload(); }}>
                      End now
                    </Button>
                  ),
              },
            ]}
          />
        )}
      </ResourceView>
      <ReasonModal request={request} onClose={() => setRequest(null)} />
    </div>
  );
}
