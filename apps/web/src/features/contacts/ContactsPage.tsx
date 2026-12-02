import { useMemo, useState } from "react";
import { useNavigate } from "react-router";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { Pagination, paginate } from "../../components/common/Pagination";
import { ResourceView } from "../../components/common/ResourceView";
import { Tabs } from "../../components/common/Tabs";
import { useToast } from "../../components/common/Toast";
import { hasPermission } from "../../config/permissions";
import { useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { contactsService, EXPORT_LIMIT_ROWS, type ContactsSnapshot } from "../../services/contactsService";
import type { Contact, CustomField, Segment } from "../../types/contacts";
import type { Actor } from "../../types/team";
import { downloadFile } from "../../utils/csv";
import { ContactDrawer } from "./components/ContactDrawer";
import { ContactFilters, type ContactFilterValues } from "./components/ContactFilters";
import { ContactFormModal } from "./components/ContactFormModal";
import { ContactsTable } from "./components/ContactsTable";
import { ImportContactsModal } from "./components/ImportContactsModal";
import { SegmentFormModal } from "./components/SegmentFormModal";
import { SegmentsPanel } from "./components/SegmentsPanel";
import { TagsFieldsPanel } from "./components/TagsFieldsPanel";
import "./contacts.css";

export type ContactsTab = "contacts" | "lists" | "tags";

const TAB_PATHS: Record<ContactsTab, string> = { contacts: "/app/contacts", lists: "/app/contacts/lists", tags: "/app/contacts/tags" };
const PAGE_SIZE = 10;

interface ContactsPageProps {
  actor: Actor;
  tab?: ContactsTab;
  /** Agents reach this page as "Customer Details". */
  title?: string;
}

/** Case-insensitive "contains" search, in one attribute or across all of them. */
function matchesSearch(c: Contact, searchIn: string, q: string, fields: CustomField[]): boolean {
  if (!q) return true;
  const has = (v: string | null | undefined) => (v ?? "").toLowerCase().includes(q);
  // Phone numbers match on digits, so spaces and brackets don't matter.
  const digits = q.replace(/\D/g, "");
  if (searchIn === "contact.name") return has(c.name);
  if (searchIn === "contact.email") return has(c.email);
  if (searchIn === "contact.phone") return digits.length > 0 && c.phone.includes(digits);
  if (searchIn.startsWith("field.")) return has(c.fields[searchIn.slice("field.".length)]);
  return has(c.name) || has(c.email) || (digits.length > 2 && c.phone.includes(digits)) || fields.some((f) => has(c.fields[f.key]));
}

export function ContactsPage({ actor, tab = "contacts", title = "Contacts" }: ContactsPageProps) {
  const navigate = useNavigate();
  const toast = useToast();
  const run = useAction();
  const resource = useResource(() => contactsService.list(actor), [actor]);
  const [filters, setFilters] = useState<ContactFilterValues>({ searchIn: "all", query: "", tagId: "all", consent: "all", sort: "newest" });
  const [page, setPage] = useState(1);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [open, setOpen] = useState<Contact | null>(null);
  const [editing, setEditing] = useState<Contact | "new" | null>(null);
  const [importing, setImporting] = useState(false);
  const [segmentEdit, setSegmentEdit] = useState<Segment | "new" | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const [bulkTag, setBulkTag] = useState("");

  const canManage = hasPermission(actor.role, "contacts:manage");
  const canExport = hasPermission(actor.role, "contacts:export");
  const isCustomers = title !== "Contacts";

  const filtered = useMemo(() => {
    const data = resource.data;
    if (!data) return [];
    const q = filters.query.trim().toLowerCase();
    // A deleted attribute falls back to searching everything.
    const known = filters.searchIn.startsWith("contact.") || data.customFields.some((f) => `field.${f.key}` === filters.searchIn);
    const searchIn = known ? filters.searchIn : "all";
    const rows = data.contacts.filter(
      (c) =>
        (filters.tagId === "all" || (filters.tagId === "default" ? c.tagIds.length === 0 : c.tagIds.includes(filters.tagId))) &&
        (filters.consent === "all" || c.consent === filters.consent) &&
        matchesSearch(c, searchIn, q, data.customFields),
    );
    return rows.sort((a, b) =>
      filters.sort === "name" ? a.name.localeCompare(b.name) : filters.sort === "oldest" ? a.createdAt.localeCompare(b.createdAt) : b.createdAt.localeCompare(a.createdAt),
    );
  }, [resource.data, filters]);

  if (!hasPermission(actor.role, "contacts:view")) {
    return <EmptyState icon="lock" title="Contacts are restricted" message="Your role can't view contacts." />;
  }

  const refresh = async () => {
    await resource.reload();
  };

  async function exportCsv(rows: Contact[]) {
    try {
      const { csv, truncated } = await contactsService.exportCsv(actor, rows);
      downloadFile(`contacts-${new Date().toISOString().slice(0, 10)}.csv`, csv);
      toast(truncated ? `Exported the first ${EXPORT_LIMIT_ROWS} contacts. Your plan limits CSV exports.` : `Exported ${rows.length} contacts.`);
    } catch (err) {
      toast(err instanceof Error ? err.message : "Export failed.", "error");
    }
  }

  function askDelete(ids: string[], label: string) {
    setConfirm({
      title: `Delete ${label}?`,
      message: "Deleted contacts can't be recovered. Their opt-in records, chats, notes and sequence progress are removed too, so export first if you need them.",
      confirmLabel: "Delete",
      destructive: true,
      onConfirm: async () => {
        if (await run(() => contactsService.remove(actor, ids), "Deleted.")) {
          setSelected(new Set());
          setOpen(null);
          await refresh();
        }
      },
    });
  }

  const header = (data: ContactsSnapshot | null) => (
    <PageHeader
      breadcrumbs={["Workspace", title]}
      title={title}
      description={
        isCustomers
          ? "Look up customer details and consent before you reply."
          : "Customer records for messaging. Only opted-in contacts receive campaigns."
      }
      actions={
        tab === "contacts" &&
        data && (
          <>
            {canExport && (
              <Button icon="download" onClick={() => exportCsv(filtered)}>
                Export
              </Button>
            )}
            {canManage && (
              <>
                <Button icon="upload" onClick={() => setImporting(true)}>
                  Import CSV
                </Button>
                <Button variant="primary" icon="plus" onClick={() => setEditing("new")}>
                  Add contact
                </Button>
              </>
            )}
          </>
        )
      }
    />
  );

  return (
    <div className="module-page">
      {header(resource.data)}
      {!isCustomers && (
        <Tabs
          label="Contacts sections"
          active={tab}
          onChange={(t) => navigate(TAB_PATHS[t])}
          tabs={[
            { id: "contacts", label: "All contacts", count: resource.data?.contacts.length },
            { id: "lists", label: "Saved lists", count: resource.data?.segments.length },
            { id: "tags", label: "Tags & fields" },
          ]}
        />
      )}

      <ResourceView resource={resource} loadingLabel="Loading contacts…">
        {(data) => (
          <section className="tab-panel" role={isCustomers ? undefined : "tabpanel"} id={`panel-${tab}`} aria-labelledby={isCustomers ? undefined : `tab-${tab}`}>
            {tab === "contacts" && (
              <>
                <ContactFilters value={filters} tags={data.tags} customFields={data.customFields} onChange={(v) => { setFilters(v); setPage(1); }} />
                {selected.size > 0 && canManage && (
                  <div className="bulk-bar" role="region" aria-label="Bulk actions">
                    <strong>{selected.size} selected</strong>
                    {data.tags.length > 0 && (
                    <>
                    <label className="visually-hidden" htmlFor="bulk-tag">
                      Tag to add
                    </label>
                    <select id="bulk-tag" className="field-select" value={bulkTag} onChange={(e) => setBulkTag(e.target.value)}>
                      <option value="">Add tag…</option>
                      {data.tags.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.name}
                        </option>
                      ))}
                    </select>
                    <Button
                      size="sm"
                      variant="secondary"
                      disabled={!bulkTag}
                      onClick={async () => {
                        if (await run(() => contactsService.addTag(actor, [...selected], bulkTag), "Tag added.")) {
                          setBulkTag("");
                          await refresh();
                        }
                      }}
                    >
                      Apply
                    </Button>
                    </>
                    )}
                    {canExport && (
                      <Button size="sm" variant="secondary" onClick={() => exportCsv(data.contacts.filter((c) => selected.has(c.id)))}>
                        Export selected
                      </Button>
                    )}
                    <Button size="sm" variant="ghost" className="btn-text-danger" onClick={() => askDelete([...selected], `${selected.size} contacts`)}>
                      Delete
                    </Button>
                    <Button size="sm" variant="ghost" onClick={() => setSelected(new Set())}>
                      Clear
                    </Button>
                  </div>
                )}
                {filtered.length === 0 ? (
                  <EmptyState
                    icon="contact"
                    title={data.contacts.length ? "No contacts match" : "No contacts yet"}
                    message={data.contacts.length ? "Try a different search or clear the filters." : "Add contacts one by one or import a CSV."}
                  />
                ) : (
                  <>
                    <ContactsTable
                      contacts={paginate(filtered, page, PAGE_SIZE)}
                      tags={data.tags}
                      selectable={canManage}
                      selected={selected}
                      onToggle={(id) => {
                        const next = new Set(selected);
                        if (next.has(id)) next.delete(id);
                        else next.add(id);
                        setSelected(next);
                      }}
                      onToggleAll={(checked) => {
                        const next = new Set(selected);
                        paginate(filtered, page, PAGE_SIZE).forEach((c) => (checked ? next.add(c.id) : next.delete(c.id)));
                        setSelected(next);
                      }}
                      onOpen={setOpen}
                    />
                    <Pagination page={page} pageSize={PAGE_SIZE} total={filtered.length} onChange={setPage} />
                  </>
                )}
              </>
            )}

            {tab === "lists" && (
              <SegmentsPanel
                data={data}
                canManage={canManage}
                onNew={() => setSegmentEdit("new")}
                onEdit={setSegmentEdit}
                onDelete={(s) =>
                  setConfirm({
                    title: `Delete "${s.name}"?`,
                    message: "The list is removed. Contacts in it are not deleted.",
                    confirmLabel: "Delete list",
                    destructive: true,
                    onConfirm: async () => {
                      if (await run(() => contactsService.deleteSegment(actor, s.id), "List deleted.")) await refresh();
                    },
                  })
                }
              />
            )}

            {tab === "tags" && (
              <TagsFieldsPanel actor={actor} data={data} canManage={canManage} onChanged={() => void refresh()} onConfirm={setConfirm} />
            )}

            <ContactDrawer
              actor={actor}
              contact={open}
              tags={data.tags}
              customFields={data.customFields}
              canManage={canManage}
              canSeeInbox={hasPermission(actor.role, "inbox:view")}
              onClose={() => setOpen(null)}
              onEdit={(c) => {
                setOpen(null);
                setEditing(c);
              }}
              onOptOut={(c) =>
                setConfirm({
                  title: `Opt out ${c.name}?`,
                  message: "They'll be excluded from every campaign. The opt-out time is recorded.",
                  confirmLabel: "Opt out",
                  destructive: true,
                  onConfirm: async () => {
                    if (await run(() => contactsService.optOut(actor, c.id), `${c.name} opted out.`)) {
                      setOpen(null);
                      await refresh();
                    }
                  },
                })
              }
              onDelete={(c) => askDelete([c.id], c.name)}
            />

            <ContactFormModal
              open={editing !== null}
              contact={editing === "new" ? null : editing}
              tags={data.tags}
              customFields={data.customFields}
              onClose={() => {
                setEditing(null);
                void refresh(); // picks up tags created inside the form
              }}
              onCreateTag={async (name) => {
                const tag = await contactsService.saveTag(actor, name);
                toast(`Tag "${tag.name}" created.`);
                return tag;
              }}
              onCreateField={async (label, type) => {
                const field = await contactsService.createField(actor, label, type);
                toast(`Attribute "${field.label}" created.`);
                return field;
              }}
              onSave={async (input) => {
                if (editing && editing !== "new") await contactsService.update(actor, editing.id, input);
                else await contactsService.create(actor, input);
                toast(editing === "new" ? "Contact added." : "Contact saved.");
                await refresh();
              }}
            />

            <SegmentFormModal
              open={segmentEdit !== null}
              segment={segmentEdit === "new" ? null : segmentEdit}
              tags={data.tags}
              customFields={data.customFields}
              contacts={data.contacts}
              onClose={() => setSegmentEdit(null)}
              onSave={async (input) => {
                await contactsService.saveSegment(actor, input, segmentEdit === "new" ? undefined : segmentEdit?.id);
                toast("List saved.");
                await refresh();
              }}
            />

            <ImportContactsModal
              actor={actor}
              open={importing}
              onClose={() => setImporting(false)}
              onImported={(r) => {
                toast(`Imported ${r.created} contacts${r.skipped ? `, skipped ${r.skipped}` : ""}.`);
                void refresh();
              }}
            />
          </section>
        )}
      </ResourceView>

      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}
