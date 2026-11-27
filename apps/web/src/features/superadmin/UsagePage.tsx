import { useState } from "react";
import { Button } from "../../components/common/Button";
import { DataTable } from "../../components/common/DataTable";
import { SelectField, TextField } from "../../components/common/Fields";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { useResource } from "../../hooks/useResource";
import { superAdminService } from "../../services/superAdminService";
import type { PlanLimits } from "../../types/billing";
import type { Organization, QuotaAdjustment } from "../../types/superAdmin";
import { formatDateTime } from "../../utils/time";
import { LIMIT_ROWS } from "../billing/components/PlanComparison";
import { ReasonModal, type ReasonRequest } from "./components/ReasonModal";

export function UsagePage() {
  const orgs = useResource(() => superAdminService.organizations(), []);
  const adjustments = useResource(() => superAdminService.quotaAdjustments(), []);
  const [request, setRequest] = useState<ReasonRequest | null>(null);

  return (
    <div className="module-page stack-lg">
      <PageHeader breadcrumbs={["Super Admin", "Usage & Quotas"]} title="Usage & Quotas" description="Seats, storage and campaign activity per tenant. Quota changes need a reason and are audited." />
      <ResourceView resource={orgs}>
        {(list) => (
          <DataTable<Organization>
            caption="Usage by organization"
            rows={list}
            rowKey={(o) => o.id}
            columns={[
              { key: "org", header: "Organization", render: (o) => <span className="member-name">{o.name}</span> },
              { key: "seats", header: "Seats", render: (o) => `${o.members}/${o.seatLimit ?? "Custom"}` },
              { key: "wa", header: "WhatsApp numbers", render: (o) => o.whatsappAccounts },
              { key: "storage", header: "Storage", render: (o) => `${o.storageUsedGb} GB` },
              { key: "camp", header: "Campaigns this month", render: (o) => o.campaignsThisMonth },
              {
                key: "adjust",
                header: <span className="visually-hidden">Adjust</span>,
                className: "col-actions",
                render: (o) => (
                  <Button size="sm" variant="ghost" onClick={() => setRequest(adjustRequest(o, async () => { await orgs.reload(); await adjustments.reload(); }))}>
                    Adjust quota
                  </Button>
                ),
              },
            ]}
          />
        )}
      </ResourceView>
      <section className="stack">
        <h2 className="panel-title">Quota adjustments</h2>
        <ResourceView resource={adjustments}>
          {(list) =>
            list.length === 0 ? (
              <p className="muted-note">No adjustments yet.</p>
            ) : (
              <DataTable<QuotaAdjustment>
                caption="Quota adjustments"
                rows={list}
                rowKey={(a) => a.id}
                columns={[
                  { key: "at", header: "When", render: (a) => formatDateTime(a.at) },
                  { key: "org", header: "Organization", render: (a) => a.orgName },
                  { key: "field", header: "Limit", render: (a) => LIMIT_ROWS.find((r) => r.key === a.field)?.label ?? a.field },
                  { key: "change", header: "Change", render: (a) => `${a.from ?? "—"} → ${a.to}` },
                  { key: "reason", header: "Reason", render: (a) => <span className="cell-note">{a.reason}</span> },
                ]}
              />
            )
          }
        </ResourceView>
      </section>
      <ReasonModal request={request} onClose={() => setRequest(null)} />
    </div>
  );
}

function adjustRequest(org: Organization, done: () => Promise<void>): ReasonRequest {
  const state = { field: "teamMembers" as keyof PlanLimits, value: "" };
  return {
    title: `Adjust a quota for ${org.name}`,
    description: "Overrides the plan limit for this organization only.",
    confirmLabel: "Save quota",
    extra: <QuotaInputs state={state} />,
    onConfirm: async (reason) => {
      await superAdminService.adjustQuota(org.id, state.field, Number(state.value), reason);
      await done();
    },
  };
}

function QuotaInputs({ state }: { state: { field: keyof PlanLimits; value: string } }) {
  const [field, setField] = useState(state.field);
  const [value, setValue] = useState(state.value);
  return (
    <div className="form-grid">
      <SelectField
        label="Limit"
        value={field}
        onChange={(e) => {
          state.field = e.target.value as keyof PlanLimits;
          setField(state.field);
        }}
        options={LIMIT_ROWS.map((r) => ({ value: r.key, label: r.label }))}
      />
      <TextField
        label="New limit"
        type="number"
        min={0}
        value={value}
        onChange={(e) => {
          state.value = e.target.value;
          setValue(e.target.value);
        }}
      />
    </div>
  );
}
