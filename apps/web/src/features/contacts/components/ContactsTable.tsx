import { Badge } from "../../../components/common/Badge";
import { DataTable, type Column } from "../../../components/common/DataTable";
import type { Contact, Tag } from "../../../types/contacts";
import { formatDate } from "../../../utils/format";
import { ConsentBadge } from "./ConsentBadge";

interface ContactsTableProps {
  contacts: Contact[];
  tags: Tag[];
  selectable: boolean;
  selected: Set<string>;
  onToggle: (id: string) => void;
  onToggleAll: (checked: boolean) => void;
  onOpen: (contact: Contact) => void;
}

export function ContactsTable({ contacts, tags, selectable, selected, onToggle, onToggleAll, onOpen }: ContactsTableProps) {
  const tagName = (id: string) => tags.find((t) => t.id === id)?.name;
  const allSelected = contacts.length > 0 && contacts.every((c) => selected.has(c.id));

  const columns: Column<Contact>[] = [
    ...(selectable
      ? [
          {
            key: "select",
            className: "col-check",
            header: (
              <input
                type="checkbox"
                aria-label="Select all on this page"
                checked={allSelected}
                onChange={(e) => onToggleAll(e.target.checked)}
              />
            ),
            render: (c: Contact) => (
              <input
                type="checkbox"
                aria-label={`Select ${c.name}`}
                checked={selected.has(c.id)}
                onClick={(e) => e.stopPropagation()}
                onChange={() => onToggle(c.id)}
              />
            ),
          },
        ]
      : []),
    {
      key: "name",
      header: "Contact",
      render: (c) => (
        <button type="button" className="link-button" onClick={(e) => { e.stopPropagation(); onOpen(c); }}>
          <span className="member-name">{c.name}</span>
          <span className="member-email">{c.phone}</span>
        </button>
      ),
    },
    { key: "email", header: "Email", render: (c) => c.email ?? <span className="muted-note">—</span> },
    {
      key: "tags",
      header: "Tags",
      render: (c) => (
        <span className="chip-list">
          {c.tagIds.length === 0 && <Badge>Default</Badge>}
          {c.tagIds.slice(0, 3).map((id) => (
            <Badge key={id}>{tagName(id)}</Badge>
          ))}
          {c.tagIds.length > 3 && <span className="muted-note">+{c.tagIds.length - 3}</span>}
        </span>
      ),
    },
    { key: "consent", header: "Consent", render: (c) => <ConsentBadge consent={c.consent} /> },
    { key: "created", header: "Added", render: (c) => formatDate(c.createdAt) },
  ];

  return <DataTable caption="Contacts" columns={columns} rows={contacts} rowKey={(c) => c.id} onRowClick={onOpen} />;
}
