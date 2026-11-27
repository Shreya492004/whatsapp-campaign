import { useMemo, useState } from "react";
import { Link, useNavigate } from "react-router";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { DataTable } from "../../components/common/DataTable";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { useToast } from "../../components/common/Toast";
import { hasPermission } from "../../config/permissions";
import { useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { templatesService } from "../../services/templatesService";
import { whatsappService } from "../../services/whatsappService";
import type { MessageTemplate, TemplateCategory, TemplateLanguage, TemplateStatus } from "../../types/templates";
import type { Actor } from "../../types/team";
import { formatRelative } from "../../utils/format";
import { CATEGORY_LABELS, LANGUAGE_LABELS, STATUS_META } from "./templateMeta";
import "./templates.css";

interface Filters {
  query: string;
  accountId: string;
  language: TemplateLanguage | "all";
  category: TemplateCategory | "all";
  status: TemplateStatus | "all";
}

export function TemplatesPage({ actor }: { actor: Actor }) {
  const navigate = useNavigate();
  const run = useAction();
  const toast = useToast();
  const resource = useResource(() => templatesService.list(actor), [actor]);
  const accounts = whatsappService.listSendingAccounts();
  const [filters, setFilters] = useState<Filters>({ query: "", accountId: "all", language: "all", category: "all", status: "all" });
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const [syncing, setSyncing] = useState(false);
  const canManage = hasPermission(actor.role, "templates:manage");

  const rows = useMemo(
    () =>
      (resource.data ?? []).filter(
        (t) =>
          (filters.accountId === "all" || t.accountId === filters.accountId) &&
          (filters.language === "all" || t.language === filters.language) &&
          (filters.category === "all" || t.category === filters.category) &&
          (filters.status === "all" || t.status === filters.status) &&
          (!filters.query || t.name.includes(filters.query.trim().toLowerCase())),
      ),
    [resource.data, filters],
  );

  if (!hasPermission(actor.role, "templates:view")) {
    return <EmptyState icon="lock" title="Templates are restricted" message="Your role can't view templates." />;
  }

  async function sync() {
    setSyncing(true);
    let changed = 0;
    const ok = await run(async () => {
      changed = await templatesService.syncStatus(actor);
    });
    setSyncing(false);
    if (!ok) return;
    await resource.reload();
    toast(changed ? `${changed} template status${changed === 1 ? "" : "es"} updated from Meta.` : "No status changes from Meta yet.");
  }

  const set = (patch: Partial<Filters>) => setFilters((f) => ({ ...f, ...patch }));

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "Templates"]}
        title="Templates"
        description="Reusable WhatsApp message formats. Meta must approve a template before campaigns can use it."
        actions={
          <>
            <Button icon="refresh" loading={syncing} onClick={() => void sync()}>
              Sync status with Meta
            </Button>
            {canManage && (
              <Button variant="primary" icon="plus" onClick={() => navigate("/app/templates/new")}>
                Create template
              </Button>
            )}
          </>
        }
      />

      <div className="toolbar">
        <label className="search-field">
          <span className="visually-hidden">Search templates</span>
          <input type="search" placeholder="Search by name" value={filters.query} onChange={(e) => set({ query: e.target.value })} />
        </label>
        <select className="field-select" aria-label="Filter by WhatsApp account" value={filters.accountId} onChange={(e) => set({ accountId: e.target.value })}>
          <option value="all">All accounts</option>
          {accounts.map((a) => (
            <option key={a.id} value={a.id}>
              {a.displayName}
            </option>
          ))}
        </select>
        <select className="field-select" aria-label="Filter by language" value={filters.language} onChange={(e) => set({ language: e.target.value as Filters["language"] })}>
          <option value="all">All languages</option>
          {Object.entries(LANGUAGE_LABELS).map(([k, v]) => (
            <option key={k} value={k}>
              {v}
            </option>
          ))}
        </select>
        <select className="field-select" aria-label="Filter by category" value={filters.category} onChange={(e) => set({ category: e.target.value as Filters["category"] })}>
          <option value="all">All categories</option>
          {Object.entries(CATEGORY_LABELS).map(([k, v]) => (
            <option key={k} value={k}>
              {v}
            </option>
          ))}
        </select>
        <select className="field-select" aria-label="Filter by status" value={filters.status} onChange={(e) => set({ status: e.target.value as Filters["status"] })}>
          <option value="all">All statuses</option>
          {Object.entries(STATUS_META).map(([k, [, label]]) => (
            <option key={k} value={k}>
              {label}
            </option>
          ))}
        </select>
      </div>

      <ResourceView resource={resource} loadingLabel="Loading templates…">
        {() =>
          rows.length === 0 ? (
            <EmptyState icon="file" title="No templates found" message="Start from the template library, create your own, or change the filters." />
          ) : (
            <DataTable<MessageTemplate>
              caption="Templates"
              rows={rows}
              rowKey={(t) => t.id}
              onRowClick={(t) => navigate(`/app/templates/${t.id}`)}
              columns={[
                {
                  key: "name",
                  header: "Name",
                  render: (t) => (
                    <div>
                      <Link className="member-name mono" to={`/app/templates/${t.id}`} onClick={(e) => e.stopPropagation()}>
                        {t.name}
                      </Link>
                      {t.rejectionReason && <div className="cell-note text-danger">{t.rejectionReason}</div>}
                    </div>
                  ),
                },
                { key: "category", header: "Category", render: (t) => CATEGORY_LABELS[t.category] },
                { key: "language", header: "Language", render: (t) => LANGUAGE_LABELS[t.language] },
                { key: "account", header: "Account", render: (t) => accounts.find((a) => a.id === t.accountId)?.displayName ?? "—" },
                {
                  key: "status",
                  header: "Status",
                  render: (t) => {
                    const [tone, label] = STATUS_META[t.status];
                    return <Badge tone={tone}>{label}</Badge>;
                  },
                },
                { key: "updated", header: "Updated", render: (t) => formatRelative(t.updatedAt) },
                {
                  key: "actions",
                  header: <span className="visually-hidden">Actions</span>,
                  className: "col-actions",
                  render: (t) =>
                    canManage && (
                      <span className="row-actions" onClick={(e) => e.stopPropagation()}>
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={async () => {
                            let copyId = "";
                            if (await run(async () => { copyId = (await templatesService.duplicate(actor, t.id)).id; }, "Template duplicated as a draft.")) {
                              navigate(`/app/templates/${copyId}`);
                            }
                          }}
                        >
                          Duplicate
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          className="btn-text-danger"
                          onClick={() =>
                            setConfirm({
                              title: `Delete ${t.name}?`,
                              message: t.status === "draft" ? "This draft will be deleted." : "This deletes the template here and requests deletion from Meta. Past campaign history is kept.",
                              confirmLabel: "Delete",
                              destructive: true,
                              onConfirm: async () => {
                                if (await run(() => templatesService.remove(actor, t.id), "Template deleted.")) await resource.reload();
                              },
                            })
                          }
                        >
                          Delete
                        </Button>
                      </span>
                    ),
                },
              ]}
            />
          )
        }
      </ResourceView>
      <p className="muted-note page-footnote">Meta usually reviews templates within minutes, but it can take up to 24 hours. In this demo, Sync approves templates that have been in review for 10 seconds.</p>
      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}
