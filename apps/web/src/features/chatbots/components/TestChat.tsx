import { useEffect, useRef, useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { answerSim, startSim, type BotContext, type SimContact, type SimState } from "../../../services/chatbotEngine";
import type { Chatbot } from "../../../types/chatbot";
import type { Contact } from "../../../types/contacts";

interface TestChatProps {
  bot: Chatbot;
  ctx: BotContext;
  contacts: Contact[];
  onPath: (visited: string[], active: string | null) => void;
  onClose: () => void;
}

const SAMPLE: SimContact = { name: "Sample Customer", email: "", tagIds: [], fields: {} };

function toSim(c: Contact | undefined): SimContact {
  return c ? { name: c.name, email: c.email ?? "", tagIds: [...c.tagIds], fields: { ...c.fields } } : structuredClone(SAMPLE);
}

/** Runs the current draft in a phone-style chat. Nothing is sent and the real contact isn't changed. */
export function TestChat({ bot, ctx, contacts, onPath, onClose }: TestChatProps) {
  const [contactId, setContactId] = useState("");
  const [state, setState] = useState<SimState>(() => startSim(bot, SAMPLE, ctx));
  const [text, setText] = useState("");
  const endRef = useRef<HTMLDivElement>(null);
  const waiting = bot.blocks.find((b) => b.id === state.waitingAt);

  useEffect(() => {
    onPath(state.path, state.waitingAt);
    endRef.current?.scrollIntoView({ block: "end" });
  }, [state, onPath]);

  function restart(id = contactId) {
    setState(startSim(bot, toSim(contacts.find((c) => c.id === id)), ctx));
    setText("");
  }

  function send(e?: FormEvent) {
    e?.preventDefault();
    if (!text.trim()) return;
    setState(answerSim(bot, state, { text }, ctx));
    setText("");
  }

  return (
    <div className="bot-test">
      <div className="bot-inspector-head">
        <h2 className="panel-title">Test chat</h2>
        <button type="button" className="icon-button" aria-label="Close test chat" onClick={onClose}>
          ×
        </button>
      </div>
      <div className="row bot-test-controls">
        <label className="visually-hidden" htmlFor="test-contact">
          Test as
        </label>
        <select
          id="test-contact"
          className="field-select"
          value={contactId}
          onChange={(e) => {
            setContactId(e.target.value);
            restart(e.target.value);
          }}
        >
          <option value="">Sample customer (empty fields)</option>
          {contacts.slice(0, 50).map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
            </option>
          ))}
        </select>
        <Button size="sm" variant="secondary" icon="refresh" onClick={() => restart()}>
          Restart
        </Button>
      </div>
      <p className="muted-note">Runs your unsaved draft. Nothing is sent and contacts aren't changed. Waits are skipped.</p>

      <div className="bot-test-phone" role="log" aria-live="polite">
        {state.lines.map((line, i) =>
          line.from === "system" ? (
            <p key={i} className="bot-test-system">
              {line.text}
            </p>
          ) : (
            <div key={i} className={`bot-test-msg from-${line.from}`}>
              <p>{line.text}</p>
              {line.options && (
                <div className={`bot-test-options${line.listButton ? " is-list" : ""}`}>
                  {line.listButton && <span className="bot-test-listbtn">☰ {line.listButton}</span>}
                  {line.options.map((o) => (
                    <button
                      key={o.id}
                      type="button"
                      disabled={state.done || state.waitingAt !== line.blockId || i !== lastPromptIndex(state)}
                      onClick={() => setState(answerSim(bot, state, { text: o.label, optionId: o.id }, ctx))}
                    >
                      {o.label}
                    </button>
                  ))}
                </div>
              )}
            </div>
          ),
        )}
        <div ref={endRef} />
      </div>

      <form className="bot-test-input" onSubmit={send}>
        <label className="visually-hidden" htmlFor="test-text">
          Reply as the customer
        </label>
        <input
          id="test-text"
          className="field-input"
          placeholder={state.done ? "The conversation ended. Restart to try again." : waiting?.type === "question" ? "Type the customer's answer…" : "Tap an option above or type it…"}
          disabled={state.done}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        <Button type="submit" variant="primary" size="sm" disabled={state.done || !text.trim()}>
          Send
        </Button>
      </form>
    </div>
  );
}

/** Only the newest prompt's options are tappable. */
function lastPromptIndex(state: SimState): number {
  for (let i = state.lines.length - 1; i >= 0; i--) if (state.lines[i].options) return i;
  return -1;
}
