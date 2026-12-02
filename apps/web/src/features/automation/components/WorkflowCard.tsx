import { Button } from "../../../components/common/Button";
import { Switch } from "../../../components/common/Fields";
import { WORKFLOW_TYPES } from "../../../config/automation";
import { chatbotService } from "../../../services/chatbotService";
import type { Workflow } from "../../../types/automation";
import { formatRelative } from "../../../utils/format";

interface WorkflowCardProps {
  workflow: Workflow;
  canManage: boolean;
  onToggle: (enabled: boolean) => void;
  onEdit: () => void;
  onDelete: () => void;
}

function summary(w: Workflow): string {
  const c = w.config;
  switch (w.type) {
    case "welcome": {
      const bot = c.chatbotId ? chatbotService.listNow().find((b) => b.id === c.chatbotId) : null;
      return `Replies: "${c.message}"${bot ? `, then starts chatbot "${bot.name}"` : ""}`;
    }
    case "keyword":
      return `Keywords: ${c.keywords}`;
    case "business_hours":
      return `Open ${c.days}, ${c.start}–${c.end}`;
    case "assign":
      return c.strategy === "round_robin" ? "Round robin across active agents" : "Always the same agent";
    case "follow_up":
      return `After ${c.afterHours} hours without a reply`;
    case "agent_notify":
      return c.event === "new_conversation" ? "When a conversation is assigned" : "When unanswered for 30 minutes";
  }
}

export function WorkflowCard({ workflow: w, canManage, onToggle, onEdit, onDelete }: WorkflowCardProps) {
  return (
    <article className={`panel workflow-card${w.enabled ? "" : " is-off"}`}>
      <header className="panel-head">
        <div>
          <span className="eyebrow">{WORKFLOW_TYPES[w.type].label}</span>
          <h3 className="panel-title">{w.name}</h3>
        </div>
        <Switch label={`${w.enabled ? "Turn off" : "Turn on"} ${w.name}`} checked={w.enabled} disabled={!canManage} onChange={onToggle} />
      </header>
      <p className="trigger-line">
        <strong>When:</strong> {WORKFLOW_TYPES[w.type].trigger.toLowerCase()}
      </p>
      <p className="workflow-summary">{summary(w)}</p>
      <footer className="panel-foot">
        <span className="muted-note">
          {w.runs} runs{w.lastRunAt ? ` · last ${formatRelative(w.lastRunAt)}` : ""}
        </span>
        {canManage && (
          <span className="row">
            <Button size="sm" variant="ghost" onClick={onEdit}>
              Edit
            </Button>
            <Button size="sm" variant="ghost" className="btn-text-danger" onClick={onDelete}>
              Delete
            </Button>
          </span>
        )}
      </footer>
    </article>
  );
}
