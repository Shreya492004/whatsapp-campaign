import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Link, useParams } from "react-router";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { SelectField, Switch, TextAreaField, TextField } from "../../components/common/Fields";
import { ResourceView } from "../../components/common/ResourceView";
import { EmptyState } from "../../components/common/EmptyState";
import { hasPermission } from "../../config/permissions";
import { useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { BLOCK_TYPES, defaultData, outputsOf, validateBot, type BotContext } from "../../services/chatbotEngine";
import { botContext, chatbotService } from "../../services/chatbotService";
import { repliesService } from "../../services/repliesService";
import { audienceData } from "../../services/audienceCache";
import type { Block, BlockType, Chatbot } from "../../types/chatbot";
import type { Actor } from "../../types/team";
import { formatRelative } from "../../utils/format";
import { BlockInspector } from "./components/BlockInspector";
import { BotCanvas, type BotCanvasHandle } from "./components/BotCanvas";
import { TestChat } from "./components/TestChat";
import "./chatbots.css";

export function ChatbotEditorPage({ actor }: { actor: Actor }) {
  const { botId = "" } = useParams();
  const resource = useResource(() => chatbotService.get(actor, botId), [actor, botId]);
  if (!hasPermission(actor.role, "automation:view")) {
    return <EmptyState icon="lock" title="Chatbots are restricted" message="Your role can't view automation." />;
  }
  return (
    <ResourceView resource={resource} loadingLabel="Loading chatbot…">
      {(bot) => <Editor key={bot.id} actor={actor} saved={bot} onSaved={resource.reload} />}
    </ResourceView>
  );
}

const PALETTE_GROUPS = ["Send", "Ask", "Logic", "Actions"] as const;
const blockId = () => `b-${crypto.randomUUID().slice(0, 8)}`;

function Editor({ actor, saved, onSaved }: { actor: Actor; saved: Chatbot; onSaved: () => Promise<void> }) {
  const run = useAction();
  const canManage = hasPermission(actor.role, "automation:manage");
  const [bot, setBot] = useState<Chatbot>(saved);
  const [selected, setSelected] = useState<string | null>(null);
  const [selectedConn, setSelectedConn] = useState<string | null>(null);
  const [panel, setPanel] = useState<"edit" | "test">("edit");
  const [path, setPath] = useState<{ visited: Set<string>; active: string | null }>({ visited: new Set(), active: null });
  const [saving, setSaving] = useState(false);
  // Remounts the settings form after Discard so its local keyword text resets.
  const [version, setVersion] = useState(0);
  const canvas = useRef<BotCanvasHandle>(null);
  const ctx: BotContext = useMemo(() => botContext(), []);
  const savedReplies = useMemo(() => repliesService.listNow(), []);
  const dirty = JSON.stringify(strip(bot)) !== JSON.stringify(strip(saved));
  const issues = useMemo(() => validateBot(bot, ctx), [bot, ctx]);
  const errors = issues.filter((i) => i.level === "error");
  const errorBlockIds = useMemo(() => new Set(errors.map((e) => e.blockId).filter((x): x is string => !!x)), [errors]);
  const selectedBlock = bot.blocks.find((b) => b.id === selected) ?? null;
  const readOnly = !canManage;

  // Warn before leaving the page with unsaved changes.
  useEffect(() => {
    if (!dirty) return;
    const warn = (e: BeforeUnloadEvent) => e.preventDefault();
    addEventListener("beforeunload", warn);
    return () => removeEventListener("beforeunload", warn);
  }, [dirty]);

  const update = useCallback((patch: Partial<Chatbot>) => setBot((b) => ({ ...b, ...patch })), []);

  function addBlock(type: Exclude<BlockType, "start">) {
    const at = canvas.current?.viewCenter() ?? { x: 300, y: 200 };
    // Nudge so repeated adds don't stack exactly on top of each other.
    const offset = (bot.blocks.length % 5) * 20;
    const block = { id: blockId(), type, x: at.x + offset, y: at.y + offset, data: defaultData(type) } as Block;
    // Auto-connect from the selected block's first free port, which is the common case.
    const from = selectedBlock && outputsOf(selectedBlock).find((o) => !bot.connections.some((c) => c.from === selectedBlock.id && c.port === o.port));
    if (selectedBlock && from) {
      block.x = selectedBlock.x + 320;
      block.y = selectedBlock.y + outputsOf(selectedBlock).findIndex((o) => o.port === from.port) * 60;
    }
    update({
      blocks: [...bot.blocks, block],
      connections: selectedBlock && from ? [...bot.connections, { id: blockId(), from: selectedBlock.id, port: from.port, to: block.id }] : bot.connections,
    });
    setSelected(block.id);
    setPanel("edit");
  }

  function updateBlock(next: Block) {
    // Drop connections whose port disappeared (e.g. a removed button option).
    const ports = new Set(outputsOf(next).map((o) => o.port));
    update({
      blocks: bot.blocks.map((b) => (b.id === next.id ? next : b)),
      connections: bot.connections.filter((c) => c.from !== next.id || ports.has(c.port)),
    });
  }

  const deleteBlock = useCallback(
    (id: string) => {
      setBot((b) => {
        const target = b.blocks.find((x) => x.id === id);
        if (!target || target.type === "start") return b;
        return { ...b, blocks: b.blocks.filter((x) => x.id !== id), connections: b.connections.filter((c) => c.from !== id && c.to !== id) };
      });
      setSelected(null);
    },
    [],
  );

  const deleteConnection = useCallback((id: string) => {
    setBot((b) => ({ ...b, connections: b.connections.filter((c) => c.id !== id) }));
    setSelectedConn(null);
  }, []);

  // Delete / Backspace removes the selected block or connection (not while typing).
  useEffect(() => {
    if (readOnly) return;
    function onKey(e: KeyboardEvent) {
      if (e.key !== "Delete" && e.key !== "Backspace") return;
      const t = e.target as HTMLElement;
      if (t.closest("input, textarea, select, [contenteditable]")) return;
      if (selectedConn) deleteConnection(selectedConn);
      else if (selected) deleteBlock(selected);
    }
    addEventListener("keydown", onKey);
    return () => removeEventListener("keydown", onKey);
  }, [readOnly, selected, selectedConn, deleteBlock, deleteConnection]);

  async function save(): Promise<boolean> {
    setSaving(true);
    const ok = await run(() => chatbotService.save(actor, bot.id, bot), "Chatbot saved.");
    setSaving(false);
    if (ok) await onSaved();
    return ok;
  }

  async function toggle(on: boolean) {
    if (on && dirty && !(await save())) return;
    if (await run(() => chatbotService.setEnabled(actor, bot.id, on), on ? "Chatbot is live." : "Chatbot turned off.")) await onSaved();
  }

  const onPath = useCallback((visited: string[], active: string | null) => setPath({ visited: new Set(visited), active }), []);
  const triggerText = bot.trigger.kind === "keyword" ? (bot.trigger.keywords.length ? `When a customer sends: ${bot.trigger.keywords.join(", ")}` : "No trigger keywords yet") : "Started by an automation rule";

  return (
    <div className="bot-editor">
      <header className="bot-editor-bar">
        <div className="bot-editor-title">
          <Link to="/app/chatbots" className="muted-note">
            ← Chatbots
          </Link>
          <h1 className="page-title">{bot.name || "Untitled chatbot"}</h1>
          <Badge tone={saved.enabled ? "success" : "neutral"}>{saved.enabled ? "Live" : "Off"}</Badge>
          <span className="muted-note">{dirty ? "Unsaved changes" : `Saved ${formatRelative(saved.updatedAt)} by ${saved.updatedBy}`}</span>
        </div>
        <div className="row">
          {errors.length > 0 && (
            <button type="button" className="bot-error-pill" onClick={() => (setSelected(null), setPanel("edit"))}>
              {errors.length} problem{errors.length > 1 ? "s" : ""}
            </button>
          )}
          <Button variant={panel === "test" ? "primary" : "secondary"} icon="play" onClick={() => setPanel(panel === "test" ? "edit" : "test")}>
            Test
          </Button>
          {canManage && (
            <>
              <Button variant="secondary" disabled={!dirty} onClick={() => (setBot(saved), setVersion((v) => v + 1))}>
                Discard
              </Button>
              <Button variant="primary" loading={saving} disabled={!dirty} onClick={() => void save()}>
                Save
              </Button>
              <span className="inline-switch">
                <Switch label="Chatbot live" checked={saved.enabled} onChange={(on) => void toggle(on)} />
                <span className="muted-note">Live</span>
              </span>
            </>
          )}
        </div>
      </header>

      <div className={`bot-editor-body${canManage ? "" : " is-readonly"}`}>
        {canManage && (
          <aside className="bot-palette" aria-label="Blocks">
            {PALETTE_GROUPS.map((group) => (
              <div key={group} className="bot-palette-group">
                <h2 className="section-label">{group}</h2>
                {(Object.keys(BLOCK_TYPES) as Exclude<BlockType, "start">[])
                  .filter((t) => BLOCK_TYPES[t].group === group)
                  .map((t) => (
                    <button key={t} type="button" className={`bot-palette-item tone-${t}`} onClick={() => addBlock(t)}>
                      <span className="member-name">{BLOCK_TYPES[t].label}</span>
                      <span className="muted-note">{BLOCK_TYPES[t].description}</span>
                    </button>
                  ))}
              </div>
            ))}
            <p className="muted-note bot-palette-tip">Tip: select a block first and the new one is connected to it automatically.</p>
          </aside>
        )}

        <BotCanvas
          ref={canvas}
          blocks={bot.blocks}
          connections={bot.connections}
          selectedBlockId={selected}
          selectedConnectionId={selectedConn}
          errorBlockIds={errorBlockIds}
          visited={panel === "test" ? path.visited : new Set()}
          activeBlockId={panel === "test" ? path.active : null}
          readOnly={readOnly}
          summary={{ ...ctx, triggerText }}
          onSelectBlock={(id) => {
            setSelected(id);
            if (id) setPanel("edit");
          }}
          onSelectConnection={setSelectedConn}
          onMoveBlock={(id, x, y) => setBot((b) => ({ ...b, blocks: b.blocks.map((blk) => (blk.id === id ? ({ ...blk, x, y } as Block) : blk)) }))}
          onConnect={(from, port, to) =>
            setBot((b) => ({ ...b, connections: [...b.connections.filter((c) => !(c.from === from && c.port === port)), { id: blockId(), from, port, to }] }))
          }
          onDeleteConnection={deleteConnection}
        />

        <aside className="bot-side" aria-label={panel === "test" ? "Test chat" : "Settings"}>
          {panel === "test" ? (
            <TestChat key={logicKey(bot)} bot={bot} ctx={ctx} contacts={audienceData()?.contacts ?? []} onPath={onPath} onClose={() => setPanel("edit")} />
          ) : selectedBlock ? (
            <BlockInspector
              block={selectedBlock}
              issues={issues.filter((i) => i.blockId === selectedBlock.id)}
              ctx={ctx}
              savedReplies={savedReplies}
              readOnly={readOnly}
              onChange={updateBlock}
              onDelete={() => deleteBlock(selectedBlock.id)}
              onClose={() => setSelected(null)}
            />
          ) : (
            <BotSettings key={version} bot={bot} readOnly={readOnly} issues={issues} onChange={update} onSelectBlock={setSelected} />
          )}
        </aside>
      </div>
    </div>
  );
}

/** Restart the test chat when the logic changes, but not when a block is only moved. */
function logicKey(b: Chatbot): string {
  return JSON.stringify([b.blocks.map((x) => [x.id, x.data]), b.connections, b.trigger]);
}

/** Fields that count as an edit (stats and timestamps don't). */
function strip(b: Chatbot) {
  return { name: b.name, description: b.description, trigger: b.trigger, blocks: b.blocks, connections: b.connections };
}

function BotSettings({ bot, readOnly, issues, onChange, onSelectBlock }: { bot: Chatbot; readOnly: boolean; issues: ReturnType<typeof validateBot>; onChange: (p: Partial<Chatbot>) => void; onSelectBlock: (id: string) => void }) {
  const [keywords, setKeywords] = useState(bot.trigger.kind === "keyword" ? bot.trigger.keywords.join(", ") : "");
  return (
    <div className="bot-inspector">
      <div className="bot-inspector-head">
        <h2 className="panel-title">Bot settings</h2>
      </div>
      <fieldset className="bot-inspector-form" disabled={readOnly}>
        <TextField label="Name" value={bot.name} onChange={(e) => onChange({ name: e.target.value })} />
        <TextAreaField label="Description" rows={2} value={bot.description} onChange={(e) => onChange({ description: e.target.value })} />
        <SelectField
          label="Starts when"
          value={bot.trigger.kind}
          onChange={(e) => onChange({ trigger: e.target.value === "keyword" ? { kind: "keyword", keywords: keywords.split(",").map((k) => k.trim()).filter(Boolean) } : { kind: "manual" } })}
          options={[
            { value: "keyword", label: "A customer sends a keyword" },
            { value: "manual", label: "Only from an automation rule" },
          ]}
        />
        {bot.trigger.kind === "keyword" && (
          <TextField
            label="Trigger keywords"
            hint="Separate with commas. The whole message must match, ignoring case."
            placeholder="hi, hello, menu"
            value={keywords}
            onChange={(e) => {
              setKeywords(e.target.value);
              onChange({ trigger: { kind: "keyword", keywords: e.target.value.split(",").map((k) => k.trim()).filter(Boolean) } });
            }}
          />
        )}
      </fieldset>
      <h3 className="section-heading">Checks</h3>
      {issues.length === 0 ? (
        <p className="muted-note">No problems found. Every path ends properly.</p>
      ) : (
        <ul className="bot-issue-list">
          {issues.map((i, n) => (
            <li key={n} className={`is-${i.level}`}>
              {i.blockId ? (
                <button type="button" onClick={() => onSelectBlock(i.blockId!)}>
                  {i.message}
                </button>
              ) : (
                i.message
              )}
            </li>
          ))}
        </ul>
      )}
      <p className="muted-note">Errors must be fixed before the bot can go live. Warnings are allowed.</p>
    </div>
  );
}
