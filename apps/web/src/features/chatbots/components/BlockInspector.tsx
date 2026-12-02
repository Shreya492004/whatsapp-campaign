import { Button } from "../../../components/common/Button";
import { SelectField, TextAreaField, TextField } from "../../../components/common/Fields";
import { BLOCK_TYPES, BUTTON_LABEL_MAX, BUTTON_LIMIT, LIST_LABEL_MAX, LIST_LIMIT, TEXT_MAX, newOption, saveTargets, type BotContext } from "../../../services/chatbotEngine";
import type { Block, BlockDataMap, BotIssue } from "../../../types/chatbot";
import type { SavedReply } from "../../../types/replies";

interface BlockInspectorProps {
  block: Block;
  issues: BotIssue[];
  ctx: BotContext;
  savedReplies: SavedReply[];
  readOnly: boolean;
  onChange: (block: Block) => void;
  onDelete: () => void;
  onClose: () => void;
}

const PLACEHOLDER_HINT = "Use {first_name}, {name} or a field key like {city} to personalise.";

/** Form for the selected block. Changes apply to the draft immediately; Save stores them. */
export function BlockInspector({ block, issues, ctx, savedReplies, readOnly, onChange, onDelete, onClose }: BlockInspectorProps) {
  function set<K extends Block["type"]>(patch: Partial<BlockDataMap[K]>) {
    onChange({ ...block, data: { ...block.data, ...patch } } as Block);
  }
  const fieldOptions = saveTargets(ctx.fields);
  const title = block.type === "start" ? "Start" : BLOCK_TYPES[block.type].label;

  return (
    <div className="bot-inspector">
      <div className="bot-inspector-head">
        <h2 className="panel-title">{title}</h2>
        <button type="button" className="icon-button" aria-label="Close block settings" onClick={onClose}>
          ×
        </button>
      </div>
      {issues.length > 0 && (
        <ul className="bot-issue-list">
          {issues.map((i, n) => (
            <li key={n} className={`is-${i.level}`}>
              {i.message}
            </li>
          ))}
        </ul>
      )}
      <fieldset className="bot-inspector-form" disabled={readOnly}>
        {block.type === "start" && <p className="muted-note">Every conversation begins here. Set what starts the bot under Bot settings (click the empty canvas).</p>}

        {block.type === "message" && (
          <>
            <TextAreaField label="Message" hint={PLACEHOLDER_HINT} rows={5} maxLength={TEXT_MAX} value={block.data.text} onChange={(e) => set<"message">({ text: e.target.value })} />
            {savedReplies.length > 0 && (
              <SelectField
                label="Or copy a saved reply"
                value=""
                onChange={(e) => {
                  const r = savedReplies.find((x) => x.id === e.target.value);
                  if (r) set<"message">({ text: r.text });
                }}
                options={[{ value: "", label: "Choose a saved reply…" }, ...savedReplies.map((r) => ({ value: r.id, label: `/${r.shortcut} · ${r.title}` }))]}
              />
            )}
          </>
        )}

        {block.type === "question" && (
          <>
            <TextAreaField label="Question" hint={PLACEHOLDER_HINT} rows={3} maxLength={TEXT_MAX} value={block.data.text} onChange={(e) => set<"question">({ text: e.target.value })} />
            <SelectField label="Save the answer to" value={block.data.saveTo} onChange={(e) => set<"question">({ saveTo: e.target.value })} options={fieldOptions} />
            <SelectField
              label="Accept"
              value={block.data.validation}
              onChange={(e) => set<"question">({ validation: e.target.value as BlockDataMap["question"]["validation"] })}
              options={[
                { value: "text", label: "Any text" },
                { value: "number", label: "A number" },
                { value: "email", label: "An email address" },
                { value: "date", label: "A date" },
              ]}
            />
            {block.data.validation !== "text" && (
              <TextField label="If the answer isn't valid, reply" placeholder={`Please send a valid ${block.data.validation}.`} value={block.data.retryText} onChange={(e) => set<"question">({ retryText: e.target.value })} />
            )}
          </>
        )}

        {(block.type === "buttons" || block.type === "list") && (
          <>
            <TextAreaField label="Message" hint={PLACEHOLDER_HINT} rows={3} maxLength={TEXT_MAX} value={block.data.text} onChange={(e) => set<"buttons">({ text: e.target.value })} />
            {block.type === "list" && <TextField label="Menu button label" maxLength={20} value={block.data.buttonLabel} onChange={(e) => set<"list">({ buttonLabel: e.target.value })} />}
            <div className="field">
              <span className="field-label">
                Options ({block.data.options.length}/{block.type === "buttons" ? BUTTON_LIMIT : LIST_LIMIT})
              </span>
              <ul className="bot-options">
                {block.data.options.map((o, i) => {
                  const max = block.type === "buttons" ? BUTTON_LABEL_MAX : LIST_LABEL_MAX;
                  return (
                    <li key={o.id}>
                      <input
                        className="field-input"
                        aria-label={`Option ${i + 1}`}
                        maxLength={max}
                        value={o.label}
                        onChange={(e) => set<"buttons">({ options: block.data.options.map((x) => (x.id === o.id ? { ...x, label: e.target.value } : x)) })}
                      />
                      <span className="muted-note">
                        {o.label.length}/{max}
                      </span>
                      <button
                        type="button"
                        className="icon-button"
                        aria-label={`Remove option ${o.label || i + 1}`}
                        disabled={block.data.options.length <= 1}
                        onClick={() => set<"buttons">({ options: block.data.options.filter((x) => x.id !== o.id) })}
                      >
                        ×
                      </button>
                    </li>
                  );
                })}
              </ul>
              <Button
                size="sm"
                variant="secondary"
                icon="plus"
                disabled={block.data.options.length >= (block.type === "buttons" ? BUTTON_LIMIT : LIST_LIMIT)}
                onClick={() => set<"buttons">({ options: [...block.data.options, newOption(`Option ${block.data.options.length + 1}`)] })}
              >
                Add option
              </Button>
              <span className="field-hint">Each option gets its own ● port. Removing an option removes its connection.</span>
            </div>
          </>
        )}

        {block.type === "condition" && (
          <>
            <SelectField
              label="Check"
              value={block.data.subject}
              onChange={(e) => set<"condition">({ subject: e.target.value as "tag" | "field" })}
              options={[
                { value: "field", label: "A contact field" },
                { value: "tag", label: "A tag", disabled: ctx.tags.length === 0 },
              ]}
            />
            {block.data.subject === "tag" ? (
              <SelectField label="Contact has tag" value={block.data.tagId} onChange={(e) => set<"condition">({ tagId: e.target.value })} options={[{ value: "", label: "Choose a tag" }, ...ctx.tags.map((t) => ({ value: t.id, label: t.name }))]} />
            ) : (
              <>
                <SelectField label="Field" value={block.data.fieldKey} onChange={(e) => set<"condition">({ fieldKey: e.target.value })} options={[{ value: "", label: "Choose a field" }, ...fieldOptions]} />
                <SelectField
                  label="Rule"
                  value={block.data.operator}
                  onChange={(e) => set<"condition">({ operator: e.target.value as BlockDataMap["condition"]["operator"] })}
                  options={[
                    { value: "equals", label: "Equals" },
                    { value: "contains", label: "Contains" },
                    { value: "is_set", label: "Is filled in" },
                  ]}
                />
                {block.data.operator !== "is_set" && <TextField label="Value" hint="Ignores upper and lower case." value={block.data.value} onChange={(e) => set<"condition">({ value: e.target.value })} />}
              </>
            )}
            <p className="muted-note">Connect the Yes and No ports to choose what happens next.</p>
          </>
        )}

        {block.type === "tag" &&
          (ctx.tags.length === 0 ? (
            <p className="alert alert-warning">This business has no tags yet. Create tags in Contacts → Tags and Segments.</p>
          ) : (
            <>
              <SelectField
                label="Action"
                value={block.data.action}
                onChange={(e) => set<"tag">({ action: e.target.value as "add" | "remove" })}
                options={[
                  { value: "add", label: "Add tag" },
                  { value: "remove", label: "Remove tag" },
                ]}
              />
              <SelectField label="Tag" value={block.data.tagId} onChange={(e) => set<"tag">({ tagId: e.target.value })} options={[{ value: "", label: "Choose a tag" }, ...ctx.tags.map((t) => ({ value: t.id, label: t.name }))]} />
            </>
          ))}

        {block.type === "set_field" && (
          <>
            <SelectField label="Field" value={block.data.fieldKey} onChange={(e) => set<"set_field">({ fieldKey: e.target.value })} options={[{ value: "", label: "Choose a field" }, ...fieldOptions]} />
            <TextField label="Value" hint="Can use placeholders like {first_name}." value={block.data.value} onChange={(e) => set<"set_field">({ value: e.target.value })} />
          </>
        )}

        {block.type === "assign" && (
          <>
            <SelectField
              label="Hand off to"
              value={block.data.target}
              onChange={(e) => set<"assign">({ target: e.target.value as "agent" | "team" })}
              options={[
                { value: "team", label: "A team (uses its routing)" },
                { value: "agent", label: "A specific agent" },
              ]}
            />
            {block.data.target === "team" ? (
              <SelectField
                label="Team"
                value={block.data.teamId}
                onChange={(e) => set<"assign">({ teamId: e.target.value })}
                options={[{ value: "", label: ctx.teams.length ? "Choose a team" : "No teams yet — create one in Routing" }, ...ctx.teams.map((t) => ({ value: t.id, label: t.name }))]}
              />
            ) : (
              <SelectField label="Agent" value={block.data.memberId} onChange={(e) => set<"assign">({ memberId: e.target.value })} options={[{ value: "", label: "Choose an agent" }, ...ctx.members.map((m) => ({ value: m.id, label: m.name }))]} />
            )}
            <TextField label="Internal note for the agent (optional)" value={block.data.note} onChange={(e) => set<"assign">({ note: e.target.value })} />
            <p className="muted-note">The bot stops here and the conversation appears in the agent's inbox.</p>
          </>
        )}

        {block.type === "wait" && (
          <TextField
            label="Wait (minutes)"
            type="number"
            min={1}
            max={1380}
            hint="Up to 23 hours, so the next message still falls inside WhatsApp's 24-hour reply window."
            value={String(block.data.minutes)}
            onChange={(e) => set<"wait">({ minutes: Math.round(Number(e.target.value)) || 0 })}
          />
        )}

        {block.type === "end" && <TextAreaField label="Closing message (optional)" hint={PLACEHOLDER_HINT} rows={3} maxLength={TEXT_MAX} value={block.data.text} onChange={(e) => set<"end">({ text: e.target.value })} />}
      </fieldset>
      {block.type !== "start" && !readOnly && (
        <Button variant="ghost" icon="trash" className="btn-text-danger" onClick={onDelete}>
          Delete block
        </Button>
      )}
    </div>
  );
}
