import { useEffect, useRef } from "react";
import { Link } from "react-router";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { KV } from "../../../components/common/KV";
import { ResourceView } from "../../../components/common/ResourceView";
import { hasPermission } from "../../../config/permissions";
import { useAction } from "../../../hooks/useAction";
import { useResource } from "../../../hooks/useResource";
import { inboxService, type RatingOutcome } from "../../../services/inboxService";
import { workspace } from "../../../services/workspace";
import type { ConversationStatus, Message, ConversationNote } from "../../../types/inbox";
import type { Actor, Member } from "../../../types/team";
import { formatDateTime, formatTime } from "../../../utils/time";
import { ConsentBadge } from "../../contacts/components/ConsentBadge";
import { Icon } from "../../../components/icons/Icon";
import { Composer } from "./Composer";
import { RatingPanel } from "./RatingPanel";
import { WaitingBadge } from "./WaitingBadge";

/** Highlights @mentions of teammates inside a note. */
function NoteText({ text, members }: { text: string; members: Member[] }) {
  const firstNames = new Set(members.map((m) => m.name.split(/\s+/)[0].toLowerCase()));
  const parts = text.split(/(@[\p{L}][\p{L}.'-]*)/u);
  return (
    <p>
      {parts.map((part, i) =>
        part.startsWith("@") && firstNames.has(part.slice(1).toLowerCase()) ? (
          <mark key={i} className="mention">
            {part}
          </mark>
        ) : (
          part
        ),
      )}
    </p>
  );
}

interface ThreadViewProps {
  actor: Actor;
  conversationId: string;
  members: Member[];
  labels: string[];
  onChanged: () => void;
}

type Item = { kind: "message"; at: string; message: Message } | { kind: "note"; at: string; note: ConversationNote };

export function ThreadView({ actor, conversationId, members, labels, onChanged }: ThreadViewProps) {
  const thread = useResource(() => inboxService.thread(actor, conversationId), [actor, conversationId]);
  const run = useAction();
  const endRef = useRef<HTMLDivElement>(null);
  const canAll = hasPermission(actor.role, "inbox:all");
  const canReply = hasPermission(actor.role, "inbox:reply");

  useEffect(() => {
    endRef.current?.scrollIntoView({ block: "end" });
  }, [thread.data]);

  async function mutate(action: () => Promise<unknown>, success?: string | (() => string)): Promise<boolean> {
    const ok = await run(action, success);
    if (ok) {
      await thread.reload();
      onChanged();
    }
    return ok;
  }

  function changeStatus(id: string, status: ConversationStatus) {
    let outcome: RatingOutcome = null;
    return mutate(
      async () => (outcome = await inboxService.setStatus(actor, id, status)),
      () => {
        const result = outcome as RatingOutcome;
        if (!result) return "Status updated.";
        return result.sent ? "Resolved. The customer was asked for a rating." : `Resolved. No rating request: ${result.reason}`;
      },
    );
  }

  return (
    <ResourceView resource={thread} loadingLabel="Loading conversation…">
      {({ conversation: c, contact, messages, notes, windowOpen, windowClosesAt, waitingSince, overdue, contactConversations, contactCampaignMessages }) => {
        const items: Item[] = [
          ...messages.map((m) => ({ kind: "message" as const, at: m.at, message: m })),
          ...notes.map((n) => ({ kind: "note" as const, at: n.at, note: n })),
        ].sort((a, b) => a.at.localeCompare(b.at));
        const tags = contact.tagIds.map((id) => workspace().tags.find((t) => t.id === id)?.name).filter(Boolean);

        return (
          <div className="thread-layout">
            <section className="thread" aria-label={`Conversation with ${contact.name}`}>
              <header className="thread-head">
                <div>
                  <h2 className="thread-title">{contact.name}</h2>
                  <p className="muted-note">
                    {contact.phone} · via {workspace().accounts.find((a) => a.id === c.accountId)?.displayName ?? "—"}
                  </p>
                  {waitingSince && <WaitingBadge since={waitingSince} overdue={overdue} />}
                </div>
                <div className="row thread-controls">
                  <button
                    type="button"
                    className={`icon-button star-toggle${c.favoriteBy?.includes(actor.id) ? " is-on" : ""}`}
                    aria-pressed={!!c.favoriteBy?.includes(actor.id)}
                    aria-label={c.favoriteBy?.includes(actor.id) ? "Remove from favorites" : "Add to favorites"}
                    title={c.favoriteBy?.includes(actor.id) ? "Remove from favorites" : "Add to favorites"}
                    onClick={() => mutate(() => inboxService.toggleFavorite(actor, c.id))}
                  >
                    <Icon name="star" className="btn-icon" />
                  </button>
                  {canAll && (
                    <Button
                      size="sm"
                      variant={c.blocked ? "secondary" : "ghost"}
                      onClick={() => mutate(() => inboxService.setBlocked(actor, c.id, !c.blocked), c.blocked ? "Contact unblocked." : "Contact blocked. The chat moved to Blocked.")}
                    >
                      {c.blocked ? "Unblock" : "Block"}
                    </Button>
                  )}
                  {canAll ? (
                    <select className="field-select" aria-label="Assign to" value={c.assigneeId ?? ""} onChange={(e) => mutate(() => inboxService.assign(actor, c.id, e.target.value || null), "Assignment updated.")}>
                      <option value="">Unassigned</option>
                      {members.map((m) => (
                        <option key={m.id} value={m.id}>
                          {m.name}
                        </option>
                      ))}
                    </select>
                  ) : (
                    c.assigneeId === null && (
                      <Button size="sm" variant="secondary" onClick={() => mutate(() => inboxService.assign(actor, c.id, actor.id), "Assigned to you.")}>
                        Assign to me
                      </Button>
                    )
                  )}
                  {canReply && (
                    <select className="field-select" aria-label="Status" value={c.status} onChange={(e) => changeStatus(c.id, e.target.value as ConversationStatus)}>
                      <option value="open">Open</option>
                      <option value="pending">Pending</option>
                      <option value="resolved">Resolved</option>
                    </select>
                  )}
                </div>
              </header>

              <div className="messages" role="log" aria-live="polite">
                {items.map((item) =>
                  item.kind === "message" ? (
                    <div key={item.message.id} className={`msg msg-${item.message.direction}`}>
                      {item.message.templateName && <span className="msg-template">Template · {item.message.templateName}</span>}
                      <p>{item.message.text}</p>
                      <span className="msg-meta">
                        {item.message.author && `${item.message.author} · `}
                        <time dateTime={item.message.at} title={formatDateTime(item.message.at)}>
                          {formatTime(item.message.at)}
                        </time>
                        {item.message.status && ` · ${item.message.status}`}
                      </span>
                    </div>
                  ) : (
                    <div key={item.note.id} className="msg msg-note">
                      <span className="msg-template">Internal note · {item.note.author}</span>
                      <NoteText text={item.note.text} members={members} />
                      <span className="msg-meta">{formatDateTime(item.note.at)}</span>
                    </div>
                  ),
                )}
                <div ref={endRef} />
              </div>

              {c.blocked && <p className="alert alert-warning thread-blocked">This contact is blocked. Their messages are hidden from the inbox and you can't reply until you unblock them.</p>}
              <Composer
                canReply={canReply && !c.blocked && (canAll || c.assigneeId === actor.id || c.assigneeId === null)}
                contactName={contact.name}
                members={members.filter((m) => m.id !== actor.id)}
                windowOpen={windowOpen}
                windowClosesAt={windowClosesAt}
                onReply={(text) => mutate(() => inboxService.reply(actor, c.id, text))}
                onNote={(text) => mutate(() => inboxService.addNote(actor, c.id, text), "Note added.")}
                onTemplate={(id) => mutate(() => inboxService.sendTemplate(actor, c.id, id), "Template sent.")}
              />
            </section>

            <aside className="contact-panel" aria-label="Contact details">
              <h3 className="section-heading">Contact</h3>
              <dl className="kv">
                <KV label="Phone">{contact.phone}</KV>
                <KV label="Email">{contact.email ?? "—"}</KV>
                <KV label="Consent">
                  <ConsentBadge consent={contact.consent} />
                </KV>
                {workspace().customFields.map((f) => (
                  <KV key={f.id} label={f.label}>
                    {contact.fields[f.key] || "—"}
                  </KV>
                ))}
                <KV label="Tags">{tags.length ? tags.join(", ") : "—"}</KV>
              </dl>
              <h3 className="section-heading">Labels</h3>
              <div className="chip-list">
                {labels.map((l) => {
                  const on = c.labels.includes(l);
                  return (
                    <button
                      key={l}
                      type="button"
                      className={`chip-toggle${on ? " is-on" : ""}`}
                      aria-pressed={on}
                      disabled={!canReply}
                      onClick={() => mutate(() => inboxService.setLabels(actor, c.id, on ? c.labels.filter((x) => x !== l) : [...c.labels, l]))}
                    >
                      {l}
                    </button>
                  );
                })}
              </div>
              <RatingPanel
                ratings={c.ratings ?? []}
                actorId={actor.id}
                canRecord={canAll}
                memberName={(id) => workspace().members.find((m) => m.id === id)?.name ?? "Former member"}
                onRecord={(score) => mutate(() => inboxService.recordRating(actor, c.id, score), "Rating recorded.")}
              />
              <h3 className="section-heading">Activity</h3>
              <ul className="history-list">
                <li>
                  <span>{contactConversations} conversation(s)</span>
                </li>
                <li>
                  <span>{contactCampaignMessages} campaign message(s) received</span>
                </li>
                <li>
                  <span>Customer since {formatDateTime(contact.createdAt)}</span>
                </li>
              </ul>
              {hasPermission(actor.role, "contacts:view") && (
                <Link className="btn btn-secondary btn-sm" to={actor.role === "agent" ? "/app/customers" : "/app/contacts"}>
                  Open in {actor.role === "agent" ? "Customer Details" : "Contacts"}
                </Link>
              )}
              {c.status === "resolved" && <Badge tone="success">Resolved</Badge>}
            </aside>
          </div>
        );
      }}
    </ResourceView>
  );
}
