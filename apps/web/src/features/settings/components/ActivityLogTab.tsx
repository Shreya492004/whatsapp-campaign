import { useMemo, useState } from "react";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { DataTable } from "../../../components/common/DataTable";
import { Pagination, paginate } from "../../../components/common/Pagination";
import { ResourceView } from "../../../components/common/ResourceView";
import { useResource } from "../../../hooks/useResource";
import { settingsService } from "../../../services/settingsService";
import type { Actor, AuditEntry } from "../../../types/team";
import { capitalize } from "../../../utils/format";
import { downloadFile, toCsv } from "../../../utils/csv";
import { formatDateTime } from "../../../utils/time";

const PAGE_SIZE = 15;

/** User, action, resource, timestamp (plan §6.10). */
export function ActivityLogTab({ actor }: { actor: Actor }) {
  const resource = useResource(() => settingsService.activity(actor), [actor]);
  const [resourceFilter, setResourceFilter] = useState("all");
  const [page, setPage] = useState(1);
  const rows = useMemo(() => (resource.data ?? []).filter((e) => resourceFilter === "all" || e.resource === resourceFilter), [resource.data, resourceFilter]);
  const resources = [...new Set((resource.data ?? []).map((e) => e.resource).filter(Boolean))] as string[];

  return (
    <ResourceView resource={resource}>
      {() => (
        <div className="stack">
          <div className="panel-bar">
            <select className="field-select" aria-label="Filter by area" value={resourceFilter} onChange={(e) => { setResourceFilter(e.target.value); setPage(1); }}>
              <option value="all">All areas</option>
              {resources.map((r) => (
                <option key={r} value={r}>
                  {capitalize(r)}
                </option>
              ))}
            </select>
            <Button icon="download" onClick={() => downloadFile("activity-log.csv", toCsv(["time", "user", "area", "action"], rows.map((e) => [e.at, e.actor, e.resource ?? "", e.action])))}>
              Export
            </Button>
          </div>
          <DataTable<AuditEntry>
            caption="Activity log"
            rows={paginate(rows, page, PAGE_SIZE)}
            rowKey={(e) => e.id}
            columns={[
              { key: "at", header: "When", render: (e) => formatDateTime(e.at) },
              { key: "who", header: "User", render: (e) => <span className="member-name">{e.actor}</span> },
              { key: "area", header: "Area", render: (e) => (e.resource ? <Badge>{capitalize(e.resource)}</Badge> : "—") },
              { key: "action", header: "Action", render: (e) => <span className="cell-note">{e.action}</span> },
            ]}
          />
          <Pagination page={page} pageSize={PAGE_SIZE} total={rows.length} onChange={setPage} />
        </div>
      )}
    </ResourceView>
  );
}
