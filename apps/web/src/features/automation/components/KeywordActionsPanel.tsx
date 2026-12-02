import { useState, type FormEvent } from "react";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../../components/common/ConfirmDialog";
import { DataTable } from "../../../components/common/DataTable";
import { EmptyState } from "../../../components/common/EmptyState";
import { Checkbox, SelectField, Switch, TextAreaField, TextField } from "../../../components/common/Fields";
import { Modal } from "../../../components/common/Modal";
import { errorMessage, useAction } from "../../../hooks/useAction";
import { automationService, findKeywordAction, type KeywordActionInput } from "../../../services/automationService";
import { chatbotService } from "../../../services/chatbotService";
import { fillReply } from "../../../services/repliesService";
import type { KeywordAction, KeywordMatch } from "../../../types/automation";
import type { SavedReply } from "../../../types/replies";
import type { Actor } from "../../../types/team";

const MATCH_LABELS: Record<KeywordMatch, [label: string, hint: string]> = {
  exact: ["Exact match", 'The whole message equals the keyword, e.g. "STOP".'],
  contains: ["Contains", 'The keyword appears anywhere, e.g. "what is the price?"'],
  fuzzy: ["Fuzzy match", 'Tolerates small typos, e.g. "delivary" matches "delivery".'],
};

interface KeywordActionsPanelProps {
  actor: Actor;
  actions: KeywordAction[];
  savedReplies: SavedReply[];
  canManage: boolean;
  onChanged: () => Promise<void>;
}

/** Instant replies triggered by keywords, checked top to bottom. Includes a tester to try a customer message. */
export function KeywordActionsPanel({ actor, actions, savedReplies, canManage, onChanged }: KeywordActionsPanelProps) {
  const run = useAction();
  const [editing, setEditing] = useState<KeywordAction | "new" | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const [probe, setProbe] = useState("");
  const result = probe.trim() ? findKeywordAction(probe) : null;
  const replyOf = (a: KeywordAction) => (a.savedReplyId ? savedReplies.find((r) => r.id === a.savedReplyId) : null);

  return (
    <div className="stack">
      <div className="panel-bar">
        <p className="muted-note">When a customer's message matches a keyword, the reply is sent instantly. The first matching action in the list wins.</p>
        {canManage && (
          <Button variant="primary" icon="plus" onClick={() => setEditing("new")}>
            New keyword action
          </Button>
        )}
      </div>

      <div className="keyword-tester">
        <TextField label="Try a customer message" placeholder='e.g. "how much is the delivary charge?"' value={probe} onChange={(e) => setProbe(e.target.value)} />
        {probe.trim() &&
          (result ? (
            <p className="alert alert-success">
              Matches <strong>"{result.keyword}"</strong> ({MATCH_LABELS[result.action.match][0].toLowerCase()}).{" "}
              {result.action.optOut && <strong>Opts the contact out. </strong>}
              {result.chatbotName ? <>Starts the chatbot "{result.chatbotName}".</> : <>Reply: "{fillReply(result.reply, { name: "Aarav Mehta" })}"</>}
            </p>
          ) : (
            <p className="muted-note">No keyword action matches. The default action would handle this message if it's on.</p>
          ))}
      </div>

      {actions.length === 0 ? (
        <EmptyState icon="zap" title="No keyword actions yet" message="Answer common questions like prices, delivery or opening hours instantly." />
      ) : (
        <DataTable<KeywordAction>
          caption="Keyword actions"
          rows={actions}
          rowKey={(a) => a.id}
          columns={[
            {
              key: "keywords",
              header: "Keywords",
              render: (a) => (
                <div className="chip-list">
                  {a.keywords.map((k) => (
                    <Badge key={k}>{k}</Badge>
                  ))}
                </div>
              ),
            },
            {
              key: "match",
              header: "Match",
              render: (a) => (
                <>
                  {MATCH_LABELS[a.match][0]} {a.optOut && <Badge tone="warning">Opts out</Badge>}
                </>
              ),
            },
            {
              key: "reply",
              header: "Reply",
              render: (a) => {
                const saved = replyOf(a);
                const bot = a.chatbotId ? chatbotService.listNow().find((b) => b.id === a.chatbotId) : null;
                if (bot) return <span className="cell-note">Starts chatbot <strong>{bot.name}</strong>{bot.enabled ? "" : " (off)"}</span>;
                return saved ? (
                  <span>
                    <span className="mono reply-shortcut">/{saved.shortcut}</span> <span className="cell-note">{saved.title}</span>
                  </span>
                ) : (
                  <span className="cell-note reply-text">{a.reply}</span>
                );
              },
            },
            { key: "triggered", header: "Triggered", render: (a) => a.triggered.toLocaleString() },
            {
              key: "on",
              header: "On",
              render: (a) => (
                <Switch
                  label={`Keyword action ${a.keywords[0]}`}
                  checked={a.enabled}
                  disabled={!canManage}
                  onChange={async (on) => {
                    if (await run(() => automationService.toggleKeywordAction(actor, a.id, on), on ? "Keyword action on." : "Keyword action off.")) await onChanged();
                  }}
                />
              ),
            },
            ...(canManage
              ? [
                  {
                    key: "actions",
                    header: <span className="visually-hidden">Actions</span>,
                    render: (a: KeywordAction) => (
                      <div className="row">
                        <Button size="sm" variant="secondary" icon="edit" onClick={() => setEditing(a)}>
                          Edit
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          icon="trash"
                          aria-label={`Delete keyword action ${a.keywords.join(", ")}`}
                          onClick={() =>
                            setConfirm({
                              title: "Delete this keyword action?",
                              message: `Messages with "${a.keywords.join('", "')}" won't get an instant reply any more.`,
                              confirmLabel: "Delete",
                              destructive: true,
                              onConfirm: async () => {
                                if (await run(() => automationService.removeKeywordAction(actor, a.id), "Keyword action deleted.")) await onChanged();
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
      )}

      <Modal open={editing !== null} title={editing && editing !== "new" ? "Edit keyword action" : "New keyword action"} description="Opted-out contacts never receive automatic replies." onClose={() => setEditing(null)}>
        <KeywordForm
          action={editing === "new" ? null : editing}
          savedReplies={savedReplies}
          onClose={() => setEditing(null)}
          onSave={async (input) => {
            await automationService.saveKeywordAction(actor, input, editing === "new" ? undefined : editing?.id);
            await onChanged();
          }}
        />
      </Modal>
      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}

function KeywordForm({ action, savedReplies, onClose, onSave }: { action: KeywordAction | null; savedReplies: SavedReply[]; onClose: () => void; onSave: (input: KeywordActionInput) => Promise<void> }) {
  const [keywords, setKeywords] = useState(action?.keywords.join(", ") ?? "");
  const [match, setMatch] = useState<KeywordMatch>(action?.match ?? "contains");
  const bots = chatbotService.listNow();
  const [source, setSource] = useState<"text" | "saved" | "bot">(action?.chatbotId ? "bot" : action?.savedReplyId ? "saved" : "text");
  const [chatbotId, setChatbotId] = useState(action?.chatbotId ?? bots[0]?.id ?? "");
  const [reply, setReply] = useState(action?.reply ?? "");
  const [savedReplyId, setSavedReplyId] = useState(action?.savedReplyId ?? savedReplies[0]?.id ?? "");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [optOut, setOptOut] = useState(action?.optOut ?? false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave({ keywords: keywords.split(","), match, reply, savedReplyId: source === "saved" ? savedReplyId || null : null, chatbotId: source === "bot" ? chatbotId || null : null, optOut });
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="form" onSubmit={submit} noValidate>
      <TextField label="Keywords" hint="Separate with commas. Matching ignores upper and lower case." placeholder="price, pricing, cost" value={keywords} data-autofocus onChange={(e) => setKeywords(e.target.value)} />
      <fieldset className="fieldset">
        <legend className="field-label">How should it match?</legend>
        <div className="type-grid">
          {(Object.keys(MATCH_LABELS) as KeywordMatch[]).map((m) => (
            <label key={m} className="role-option">
              <input type="radio" name="ka-match" checked={match === m} onChange={() => setMatch(m)} />
              <span>
                <span className="role-option-title">{MATCH_LABELS[m][0]}</span>
                <span className="role-option-description">{MATCH_LABELS[m][1]}</span>
              </span>
            </label>
          ))}
        </div>
      </fieldset>
      <SelectField
        label="Then"
        value={source}
        onChange={(e) => setSource(e.target.value as "text" | "saved" | "bot")}
        options={[
          { value: "text", label: "Reply with a custom message" },
          { value: "saved", label: "Reply with a saved reply", disabled: savedReplies.length === 0 },
          { value: "bot", label: "Start a chatbot", disabled: bots.length === 0 },
        ]}
      />
      {source === "bot" ? (
        <SelectField
          label="Chatbot"
          hint="The bot takes over the conversation from its start block."
          value={chatbotId}
          onChange={(e) => setChatbotId(e.target.value)}
          options={bots.map((b) => ({ value: b.id, label: b.enabled ? b.name : `${b.name} (off)` }))}
        />
      ) : source === "saved" ? (
        <SelectField label="Saved reply" value={savedReplyId} onChange={(e) => setSavedReplyId(e.target.value)} options={savedReplies.map((r) => ({ value: r.id, label: `/${r.shortcut} · ${r.title}` }))} />
      ) : (
        <TextAreaField label="Reply" hint="Use {first_name} to greet the customer by name." rows={4} maxLength={4096} value={reply} onChange={(e) => setReply(e.target.value)} />
      )}
      <Checkbox
        label="Also opt the contact out"
        description="For words like STOP: the contact is excluded from campaigns and sequences. Use exact match so ordinary sentences don't trigger it."
        checked={optOut}
        onChange={setOptOut}
      />
      {error && <p className="alert alert-danger">{error}</p>}
      <div className="modal-footer">
        <Button type="button" variant="secondary" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={saving}>
          {action ? "Save changes" : "Create"}
        </Button>
      </div>
    </form>
  );
}
