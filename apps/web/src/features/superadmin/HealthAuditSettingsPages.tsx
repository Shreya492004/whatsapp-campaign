import { Badge } from "../../components/common/Badge";
import { ActivityLog } from "../../components/common/ActivityLog";
import { Button } from "../../components/common/Button";
import { DataTable } from "../../components/common/DataTable";
import { Switch } from "../../components/common/Fields";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { resetDemoData } from "../../services/superAdminStore";
import { superAdminService } from "../../services/superAdminService";
import type { IntegrationIncident } from "../../types/superAdmin";
import { capitalize } from "../../utils/format";
import { formatDateTime } from "../../utils/time";

export function HealthPage() {
  const resource = useResource(() => superAdminService.incidents(), []);
  const run = useAction();
  return (
    <div className="module-page">
      <PageHeader breadcrumbs={["Super Admin", "Integration Health"]} title="Integration Health" description="WhatsApp connection, webhook and queue problems across tenants." />
      <ResourceView resource={resource}>
        {(list) => (
          <DataTable<IntegrationIncident>
            caption="Incidents"
            rows={[...list].sort((a, b) => Number(a.resolved) - Number(b.resolved) || b.at.localeCompare(a.at))}
            rowKey={(i) => i.id}
            rowClassName={(i) => (i.resolved ? "row-muted" : undefined)}
            columns={[
              { key: "at", header: "When", render: (i) => formatDateTime(i.at) },
              { key: "kind", header: "Area", render: (i) => <Badge>{capitalize(i.kind)}</Badge> },
              { key: "org", header: "Organization", render: (i) => i.orgName },
              { key: "msg", header: "Problem", render: (i) => <span className="cell-note">{i.message}</span> },
              { key: "state", header: "Status", render: (i) => (i.resolved ? <Badge tone="success">Resolved</Badge> : <Badge tone="danger">Open</Badge>) },
              {
                key: "act",
                header: <span className="visually-hidden">Resolve</span>,
                className: "col-actions",
                render: (i) =>
                  !i.resolved && (
                    <Button size="sm" variant="ghost" onClick={async () => { if (await run(() => superAdminService.resolveIncident(i.id), "Marked resolved.")) await resource.reload(); }}>
                      Mark resolved
                    </Button>
                  ),
              },
            ]}
          />
        )}
      </ResourceView>
    </div>
  );
}

export function PlatformAuditPage() {
  const resource = useResource(() => superAdminService.audit(), []);
  return (
    <div className="module-page">
      <PageHeader breadcrumbs={["Super Admin", "Audit Logs"]} title="Audit Logs" description="Every sensitive Super Admin and support action, with the reason given." />
      <ResourceView resource={resource}>{(list) => <ActivityLog entries={list} />}</ResourceView>
    </div>
  );
}

export function PlatformSettingsPage() {
  const resource = useResource(() => superAdminService.flags(), []);
  const run = useAction();
  return (
    <div className="module-page">
      <PageHeader breadcrumbs={["Super Admin", "Platform Settings"]} title="Platform Settings" description="Global feature flags. Changes are audited." />
      <ResourceView resource={resource}>
        {(flags) => (
          <ul className="flag-list">
            {flags.map((f) => (
              <li key={f.key} className="panel panel-bar">
                <div>
                  <p className="member-name">{f.label}</p>
                  <p className="muted-note">{f.description}</p>
                </div>
                <Switch
                  label={f.label}
                  checked={f.enabled}
                  onChange={async (v) => {
                    if (await run(() => superAdminService.setFlag(f.key, v), `${f.label} ${v ? "enabled" : "disabled"}.`)) await resource.reload();
                  }}
                />
              </li>
            ))}
          </ul>
        )}
      </ResourceView>
      <section className="panel panel-bar demo-reset">
        <div>
          <p className="member-name">Reset demo data</p>
          <p className="muted-note">Demo build only: deletes every business created in this browser and restores the sample data.</p>
        </div>
        <Button variant="danger" onClick={resetDemoData}>
          Reset
        </Button>
      </section>
    </div>
  );
}
