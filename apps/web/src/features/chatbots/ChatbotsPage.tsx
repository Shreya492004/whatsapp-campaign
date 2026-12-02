import { useState, type FormEvent } from "react";
import { useNavigate } from "react-router";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { EmptyState } from "../../components/common/EmptyState";
import { Switch, TextField } from "../../components/common/Fields";
import { Modal } from "../../components/common/Modal";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { hasPermission } from "../../config/permissions";
import { errorMessage, useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { chatbotService } from "../../services/chatbotService";
import type { Actor } from "../../types/team";
import { formatRelative } from "../../utils/format";
import "./chatbots.css";

/** All chatbots of the business, with on/off, duplicate and delete. */
export function ChatbotsPage({ actor }: { actor: Actor }) {
  const resource = useResource(() => chatbotService.list(actor), [actor]);
  const run = useAction();
  const navigate = useNavigate();
  const [creating, setCreating] = useState(false);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const canManage = hasPermission(actor.role, "automation:manage");

  if (!hasPermission(actor.role, "automation:view")) {
    return <EmptyState icon="lock" title="Chatbots are restricted" message="Your role can't view automation." />;
  }

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "Automation", "Chatbots"]}
        title="Chatbots"
        description="Guided conversations built from blocks: messages, buttons, questions and conditions. Hand off to a person whenever needed."
        actions={
          canManage && (
            <Button variant="primary" icon="plus" onClick={() => setCreating(true)}>
              New chatbot
            </Button>
          )
        }
      />
      <ResourceView resource={resource} loadingLabel="Loading chatbots…">
        {(bots) =>
          bots.length === 0 ? (
            <EmptyState
              icon="chat"
              title="No chatbots yet"
              message="Build a menu that answers common questions and collects details before an agent joins."
              action={canManage ? <Button variant="primary" icon="plus" onClick={() => setCreating(true)}>New chatbot</Button> : undefined}
            />
          ) : (
            <div className="card-grid">
              {bots.map((b) => (
                <article key={b.id} className={`panel bot-card${b.enabled ? "" : " is-off"}`}>
                  <header className="panel-head">
                    <div>
                      <span className="eyebrow">{b.trigger.kind === "keyword" ? `Keywords: ${b.trigger.keywords.join(", ") || "none"}` : "Started by automation rules"}</span>
                      <h2 className="panel-title">{b.name}</h2>
                    </div>
                    <Switch
                      label={`${b.enabled ? "Turn off" : "Turn on"} ${b.name}`}
                      checked={b.enabled}
                      disabled={!canManage}
                      onChange={async (on) => {
                        if (await run(() => chatbotService.setEnabled(actor, b.id, on), on ? "Chatbot is live." : "Chatbot turned off.")) await resource.reload();
                      }}
                    />
                  </header>
                  <p className="workflow-summary">{b.description || "No description."}</p>
                  <div className="row bot-card-stats">
                    <Badge>{b.blocks.length - 1} blocks</Badge>
                    <span className="muted-note">
                      {b.runs.toLocaleString()} conversations{b.runs ? ` · ${Math.round((b.completed / b.runs) * 100)}% finished` : ""}
                    </span>
                  </div>
                  <footer className="panel-foot">
                    <span className="muted-note">Edited {formatRelative(b.updatedAt)} by {b.updatedBy}</span>
                    <span className="row">
                      <Button size="sm" variant="secondary" onClick={() => navigate(`/app/chatbots/${b.id}`)}>
                        {canManage ? "Edit" : "View"}
                      </Button>
                      {canManage && (
                        <>
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={async () => {
                              let id = "";
                              if (await run(async () => (id = (await chatbotService.duplicate(actor, b.id)).id), "Chatbot duplicated. The copy is off.")) navigate(`/app/chatbots/${id}`);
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
                                title: `Delete "${b.name}"?`,
                                message: "The chatbot stops immediately and can't be restored. Conversations already in progress are handed to the team.",
                                confirmLabel: "Delete",
                                destructive: true,
                                onConfirm: async () => {
                                  if (await run(() => chatbotService.remove(actor, b.id), "Chatbot deleted.")) await resource.reload();
                                },
                              })
                            }
                          >
                            Delete
                          </Button>
                        </>
                      )}
                    </span>
                  </footer>
                </article>
              ))}
            </div>
          )
        }
      </ResourceView>
      <Modal open={creating} title="New chatbot" description="You'll build it on a canvas next. It stays off until you turn it on." onClose={() => setCreating(false)}>
        <CreateForm
          onClose={() => setCreating(false)}
          onCreate={async (name) => {
            const bot = await chatbotService.create(actor, name);
            navigate(`/app/chatbots/${bot.id}`);
          }}
        />
      </Modal>
      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}

function CreateForm({ onClose, onCreate }: { onClose: () => void; onCreate: (name: string) => Promise<void> }) {
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await onCreate(name);
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  }

  return (
    <form className="form" onSubmit={submit} noValidate>
      <TextField label="Name" placeholder="Order support menu" value={name} data-autofocus onChange={(e) => setName(e.target.value)} error={error} />
      <div className="modal-footer">
        <Button type="button" variant="secondary" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={busy}>
          Create and open
        </Button>
      </div>
    </form>
  );
}
