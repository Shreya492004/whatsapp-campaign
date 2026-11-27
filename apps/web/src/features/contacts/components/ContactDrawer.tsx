import { Link } from "react-router";
import { Badge } from "../../../components/common/Badge";
import { KV } from "../../../components/common/KV";
import { Button } from "../../../components/common/Button";
import { Modal } from "../../../components/common/Modal";
import { ResourceView } from "../../../components/common/ResourceView";
import { useResource } from "../../../hooks/useResource";
import { contactsService } from "../../../services/contactsService";
import type { Contact, CustomField, Tag } from "../../../types/contacts";
import type { Actor } from "../../../types/team";
import { capitalize, formatDate, formatRelative } from "../../../utils/format";
import { formatDateTime } from "../../../utils/time";
import { ConsentBadge } from "./ConsentBadge";

interface ContactDrawerProps {
  actor: Actor;
  contact: Contact | null;
  tags: Tag[];
  customFields: CustomField[];
  canManage: boolean;
  canSeeInbox: boolean;
  onClose: () => void;
  onEdit: (contact: Contact) => void;
  onOptOut: (contact: Contact) => void;
  onDelete: (contact: Contact) => void;
}

export function ContactDrawer(props: ContactDrawerProps) {
  return (
    <Modal open={props.contact !== null} title={props.contact?.name ?? ""} description={props.contact?.phone} onClose={props.onClose} variant="drawer">
      {props.contact && <DrawerBody {...props} contact={props.contact} />}
    </Modal>
  );
}

function DrawerBody({ actor, contact, tags, customFields, canManage, canSeeInbox, onEdit, onOptOut, onDelete }: ContactDrawerProps & { contact: Contact }) {
  const detail = useResource(() => contactsService.detail(actor, contact.id), [actor, contact.id]);

  return (
    <div className="stack">
      {canManage && (
        <div className="row">
          <Button size="sm" variant="secondary" icon="edit" onClick={() => onEdit(contact)}>
            Edit
          </Button>
          {contact.consent !== "opted_out" && (
            <Button size="sm" variant="secondary" onClick={() => onOptOut(contact)}>
              Opt out
            </Button>
          )}
          <Button size="sm" variant="ghost" className="btn-text-danger" icon="trash" onClick={() => onDelete(contact)}>
            Delete
          </Button>
        </div>
      )}

      <section className="drawer-section">
        <h3 className="section-heading">Details</h3>
        <dl className="kv">
          <KV label="Email">{contact.email ?? "—"}</KV>
          {customFields.map((f) => (
            <KV key={f.id} label={f.label}>
              {contact.fields[f.key] || "—"}
            </KV>
          ))}
          <KV label="Tags">
            <span className="chip-list">
              {contact.tagIds.length ? contact.tagIds.map((id) => <Badge key={id}>{tags.find((t) => t.id === id)?.name}</Badge>) : <Badge>Default</Badge>}
            </span>
          </KV>
          <KV label="Added">{formatDate(contact.createdAt)}</KV>
        </dl>
      </section>

      <section className="drawer-section">
        <h3 className="section-heading">Consent</h3>
        <dl className="kv">
          <KV label="Status">
            <ConsentBadge consent={contact.consent} />
          </KV>
          <KV label="Source">{contact.consentSource ?? "—"}</KV>
          <KV label="Recorded">{contact.consentAt ? formatDateTime(contact.consentAt) : "—"}</KV>
          {contact.optedOutAt && <KV label="Opted out">{formatDateTime(contact.optedOutAt)}</KV>}
        </dl>
        {contact.consent === "opted_out" && (
          <p className="muted-note">This contact is suppressed from all campaigns.</p>
        )}
      </section>

      <ResourceView resource={detail} loadingLabel="Loading history…">
        {(d) => (
          <>
            <section className="drawer-section">
              <h3 className="section-heading">Conversations</h3>
              {d.conversations.length === 0 ? (
                <p className="muted-note">No conversations yet.</p>
              ) : (
                <ul className="history-list">
                  {d.conversations.map((c) => (
                    <li key={c.id}>
                      {canSeeInbox ? <Link to={`/app/inbox?c=${c.id}`}>{c.preview}</Link> : <span>{c.preview}</span>}
                      <span className="muted-note">
                        {capitalize(c.status)} · {formatRelative(c.lastMessageAt)}
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </section>
            <section className="drawer-section">
              <h3 className="section-heading">Campaigns received</h3>
              {d.campaigns.length === 0 ? (
                <p className="muted-note">Not included in any campaign yet.</p>
              ) : (
                <ul className="history-list">
                  {d.campaigns.map((c) => (
                    <li key={c.id}>
                      <span>{c.name}</span>
                      <span className="muted-note">
                        {capitalize(c.status)} · {formatDate(c.at)}
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          </>
        )}
      </ResourceView>
    </div>
  );
}
