import { useMemo, useState, type FormEvent } from "react";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { DataTable } from "../../components/common/DataTable";
import { EmptyState } from "../../components/common/EmptyState";
import { TextAreaField, TextField } from "../../components/common/Fields";
import { Modal } from "../../components/common/Modal";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { Icon } from "../../components/icons/Icon";
import { hasPermission } from "../../config/permissions";
import { errorMessage, useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { fillReply, repliesService, type SavedReplyInput } from "../../services/repliesService";
import type { SavedReply } from "../../types/replies";
import type { Actor } from "../../types/team";
import { formatDate } from "../../utils/format";
import "./inbox.css";

/** Library of ready-made replies. Agents insert them in the inbox by typing "/" and the shortcut. */
export function SavedRepliesPage({ actor }: { actor: Actor }) {
  const resource = useResource(() => repliesService.list(actor), [actor]);
  const run = useAction();
  const [query, setQuery] = useState("");
  const [editing, setEditing] = useState<SavedReply | "new" | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const canManage = hasPermission(actor.role, "replies:manage");

  const rows = useMemo(() => {
    const q = query.trim().toLowerCase().replace(/^\//, "");
    return (resource.data ?? []).filter((r) => !q || r.shortcut.includes(q) || r.title.toLowerCase().includes(q) || r.text.toLowerCase().includes(q));
  }, [resource.data, query]);

  if (!hasPermission(actor.role, "inbox:view")) {
    return <EmptyState icon="lock" title="Saved replies are restricted" message="Your role doesn't handle conversations." />;
  }

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "Team Inbox", "Saved Replies"]}
        title="Saved Replies"
        description='Ready-made answers for common questions. In the inbox, type "/" followed by the shortcut to insert one.'
        actions={
          canManage && (
            <Button variant="primary" icon="plus" onClick={() => setEditing("new")}>
              New saved reply
            </Button>
          )
        }
      />
      <ResourceView resource={resource} loadingLabel="Loading saved replies…">
        {(all) =>
          all.length === 0 ? (
            <EmptyState
              icon="note"
              title="No saved replies yet"
              message={canManage ? "Save answers you type often, like prices, delivery times or opening hours." : "An owner or admin can add saved replies for the team."}
              action={canManage ? <Button variant="primary" icon="plus" onClick={() => setEditing("new")}>New saved reply</Button> : undefined}
            />
          ) : (
            <div className="stack">
              <label className="search-field replies-search">
                <Icon name="search" className="btn-icon" />
                <span className="visually-hidden">Search saved replies</span>
                <input type="search" placeholder="Search shortcut, title or text" value={query} onChange={(e) => setQuery(e.target.value)} />
              </label>
              <DataTable<SavedReply>
                caption="Saved replies"
                rows={rows}
                rowKey={(r) => r.id}
                columns={[
                  { key: "shortcut", header: "Shortcut", render: (r) => <span className="mono reply-shortcut">/{r.shortcut}</span> },
                  {
                    key: "reply",
                    header: "Reply",
                    render: (r) => (
                      <div>
                        <div className="member-name">{r.title}</div>
                        <div className="cell-note reply-text">{r.text}</div>
                      </div>
                    ),
                  },
                  { key: "by", header: "Last updated", render: (r) => <span className="cell-note">{formatDate(r.updatedAt)} · {r.createdBy}</span> },
                  ...(canManage
                    ? [
                        {
                          key: "actions",
                          header: <span className="visually-hidden">Actions</span>,
                          render: (r: SavedReply) => (
                            <div className="row">
                              <Button size="sm" variant="secondary" icon="edit" onClick={() => setEditing(r)}>
                                Edit
                              </Button>
                              <Button
                                size="sm"
                                variant="ghost"
                                icon="trash"
                                aria-label={`Delete /${r.shortcut}`}
                                onClick={() =>
                                  setConfirm({
                                    title: `Delete "/${r.shortcut}"?`,
                                    message: "Agents won't be able to insert this reply any more. Messages already sent aren't affected.",
                                    confirmLabel: "Delete",
                                    destructive: true,
                                    onConfirm: async () => {
                                      if (await run(() => repliesService.remove(actor, r.id), "Saved reply deleted.")) await resource.reload();
                                    },
                                  })
                                }
                              />
                            </div>
                          ),
                        },
                      ]
                    : []),
                ]}
              />
              {rows.length === 0 && <p className="muted-note">No saved replies match "{query}".</p>}
            </div>
          )
        }
      </ResourceView>
      <Modal
        open={editing !== null}
        title={editing && editing !== "new" ? `Edit /${editing.shortcut}` : "New saved reply"}
        description="Use {first_name} or {name} to fill in the customer's name."
        onClose={() => setEditing(null)}
      >
        <ReplyForm
          reply={editing === "new" ? null : editing}
          onClose={() => setEditing(null)}
          onSave={async (input) => {
            await repliesService.save(actor, input, editing === "new" ? undefined : editing?.id);
            await resource.reload();
          }}
        />
      </Modal>
      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}

function ReplyForm({ reply, onClose, onSave }: { reply: SavedReply | null; onClose: () => void; onSave: (input: SavedReplyInput) => Promise<void> }) {
  const [input, setInput] = useState<SavedReplyInput>({ shortcut: reply?.shortcut ?? "", title: reply?.title ?? "", text: reply?.text ?? "" });
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave(input);
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="form" onSubmit={submit} noValidate>
      <div className="form-grid">
        <TextField
          label="Shortcut"
          hint="Agents type /shortcut in the reply box."
          placeholder="price"
          value={input.shortcut}
          data-autofocus
          onChange={(e) => setInput({ ...input, shortcut: e.target.value.toLowerCase().replace(/\s+/g, "-") })}
        />
        <TextField label="Title" placeholder="Pricing request" value={input.title} onChange={(e) => setInput({ ...input, title: e.target.value })} />
        <TextAreaField label="Reply text" rows={5} className="span-2" maxLength={4096} value={input.text} onChange={(e) => setInput({ ...input, text: e.target.value })} />
      </div>
      {input.text.trim() && (
        <div className="reply-preview">
          <span className="field-label">Preview for "Aarav Mehta"</span>
          <p className="msg msg-out">{fillReply(input.text, { name: "Aarav Mehta" })}</p>
        </div>
      )}
      {error && <p className="alert alert-danger">{error}</p>}
      <div className="modal-footer">
        <Button type="button" variant="secondary" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={saving}>
          {reply ? "Save changes" : "Create reply"}
        </Button>
      </div>
    </form>
  );
}
