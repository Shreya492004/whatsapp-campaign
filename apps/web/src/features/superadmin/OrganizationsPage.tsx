import { useMemo, useState } from "react";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { DataTable } from "../../components/common/DataTable";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { useToast } from "../../components/common/Toast";
import { useResource } from "../../hooks/useResource";
import { superAdminService } from "../../services/superAdminService";
import type { Organization } from "../../types/superAdmin";
import { capitalize, formatDate } from "../../utils/format";
import { SUBSCRIPTION_STATUS } from "../billing/BillingPage";
import { ReasonModal, type ReasonRequest } from "./components/ReasonModal";

export function OrganizationsPage() {
  const resource = useResource(() => superAdminService.organizations(), []);
  const toast = useToast();
  const [query, setQuery] = useState("");
  const [request, setRequest] = useState<ReasonRequest | null>(null);
  const rows = useMemo(
    () => (resource.data ?? []).filter((o) => !query || `${o.name} ${o.ownerEmail}`.toLowerCase().includes(query.toLowerCase())),
    [resource.data, query],
  );

  return (
    <div className="module-page">
      <PageHeader breadcrumbs={["Super Admin", "Organizations"]} title="Organizations" description="Search tenants and view plan, usage and connection status. Suspensions need a reason and are audited." />
      <div className="toolbar">
        <label className="search-field">
          <span className="visually-hidden">Search organizations</span>
          <input type="search" placeholder="Search name or owner email" value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
      </div>
      <ResourceView resource={resource}>
        {() => (
          <DataTable<Organization>
            caption="Organizations"
            rows={rows}
            rowKey={(o) => o.id}
            columns={[
              {
                key: "name",
                header: "Organization",
                render: (o) => (
                  <div>
                    <div className="member-name">{o.name}</div>
                    <div className="member-email">{o.ownerEmail}</div>
                    {o.suspendedReason && <div className="cell-note text-danger">{o.suspendedReason}</div>}
                  </div>
                ),
              },
              { key: "plan", header: "Plan", render: (o) => capitalize(o.planId) },
              { key: "status", header: "Status", render: (o) => <Badge tone={SUBSCRIPTION_STATUS[o.status][0]}>{SUBSCRIPTION_STATUS[o.status][1]}</Badge> },
              { key: "seats", header: "Seats", render: (o) => `${o.members}/${o.seatLimit ?? "∞"}` },
              { key: "wa", header: "WhatsApp", render: (o) => (o.whatsappAccounts ? <Badge tone={o.whatsappHealthy ? "success" : "danger"}>{o.whatsappAccounts} · {o.whatsappHealthy ? "Healthy" : "Issue"}</Badge> : <span className="muted-note">None</span>) },
              { key: "storage", header: "Storage", render: (o) => `${o.storageUsedGb} GB` },
              { key: "created", header: "Created", render: (o) => formatDate(o.createdAt) },
              {
                key: "actions",
                header: <span className="visually-hidden">Actions</span>,
                className: "col-actions",
                render: (o) => (
                  <span className="row-actions">
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() =>
                        setRequest({
                          title: `Support access to ${o.name}`,
                          description: "Read-only access for one hour. The organization's audit trail records it.",
                          confirmLabel: "Start access",
                          onConfirm: async (reason) => {
                            await superAdminService.startSupport(o.id, reason);
                            toast("Support access started.");
                          },
                        })
                      }
                    >
                      Support access
                    </Button>
                    {o.status === "suspended" ? (
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() =>
                          setRequest({
                            title: `Reactivate ${o.name}?`,
                            description: "Sending and logins resume immediately.",
                            confirmLabel: "Reactivate",
                            onConfirm: async (reason) => {
                              await superAdminService.setOrgStatus(o.id, "active", reason);
                              toast(`${o.name} reactivated.`);
                              await resource.reload();
                            },
                          })
                        }
                      >
                        Reactivate
                      </Button>
                    ) : (
                      o.status !== "cancelled" && (
                        <Button
                          size="sm"
                          variant="ghost"
                          className="btn-text-danger"
                          onClick={() =>
                            setRequest({
                              title: `Suspend ${o.name}?`,
                              description: "Campaign sending stops. Data is kept and the owner sees a suspension notice.",
                              confirmLabel: "Suspend",
                              destructive: true,
                              onConfirm: async (reason) => {
                                await superAdminService.setOrgStatus(o.id, "suspended", reason);
                                toast(`${o.name} suspended.`);
                                await resource.reload();
                              },
                            })
                          }
                        >
                          Suspend
                        </Button>
                      )
                    )}
                  </span>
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
