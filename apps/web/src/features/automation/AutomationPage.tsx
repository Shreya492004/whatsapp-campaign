import { useState } from "react";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { DataTable } from "../../components/common/DataTable";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { Tabs } from "../../components/common/Tabs";
import { Icon } from "../../components/icons/Icon";
import { hasPermission } from "../../config/permissions";
import { useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { automationService } from "../../services/automationService";
import { teamService } from "../../services/teamService";
import type { Workflow, WorkflowRun } from "../../types/automation";
import type { Actor } from "../../types/team";
import { formatDateTime } from "../../utils/time";
import { WorkflowCard } from "./components/WorkflowCard";
import { WorkflowFormModal } from "./components/WorkflowFormModal";
import { DefaultActionPanel } from "./components/DefaultActionPanel";
import { KeywordActionsPanel } from "./components/KeywordActionsPanel";
import { RuleOrderList } from "./components/RuleOrderList";
import "./automation.css";

type TabId = "workflows" | "keywords" | "default" | "history" | "safety";

export function AutomationPage({ actor }: { actor: Actor }) {
  const resource = useResource(() => automationService.list(actor), [actor]);
  const run = useAction();
  const [tab, setTab] = useState<TabId>("workflows");
  const [editing, setEditing] = useState<Workflow | "new" | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const [reordering, setReordering] = useState(false);
  const canManage = hasPermission(actor.role, "automation:manage");

  if (!hasPermission(actor.role, "automation:view")) {
    return <EmptyState icon="lock" title="Automation is restricted" message="Your role can't manage automation." />;
  }

  const data = resource.data;
  const atLimit = !!data && data.limit !== null && data.workflows.length >= data.limit;

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "Automation"]}
        title="Automation"
        description="Automatic replies and routing for common situations."
        actions={
          canManage && (
            <Button variant="primary" icon="plus" disabled={!data || atLimit} title={atLimit ? "Workflow limit reached" : undefined} onClick={() => setEditing("new")}>
              New workflow
            </Button>
          )
        }
      />
      <Tabs
        label="Automation sections"
        active={tab}
        onChange={setTab}
        tabs={[
          { id: "workflows", label: "Workflows", count: data?.workflows.length },
          { id: "keywords", label: "Keyword actions", count: data?.keywordActions.length },
          { id: "default", label: "Default action" },
          { id: "history", label: "Run history" },
          { id: "safety", label: "Safety rules" },
        ]}
      />
      <section className="tab-panel" role="tabpanel" id={`panel-${tab}`} aria-labelledby={`tab-${tab}`}>
        <ResourceView resource={resource} loadingLabel="Loading workflows…">
          {(d) => (
            <>
              {tab === "workflows" && (
                <div className="stack">
                  <div className="panel-bar">
                    <p className="muted-note">
                      {d.workflows.length} of {d.limit ?? "unlimited"} workflows used on the {d.planName} plan. Rules are checked in order, top to bottom.
                    </p>
                    {canManage && d.workflows.length > 1 && !reordering && (
                      <Button size="sm" variant="secondary" icon="list" onClick={() => setReordering(true)}>
                        Reorder
                      </Button>
                    )}
                  </div>
                  {reordering ? (
                    <RuleOrderList
                      workflows={d.workflows}
                      onCancel={() => setReordering(false)}
                      onSave={async (ids) => {
                        if (await run(() => automationService.reorder(actor, ids), "Rule order saved.")) {
                          setReordering(false);
                          await resource.reload();
                        }
                      }}
                    />
                  ) : d.workflows.length === 0 ? (
                    <EmptyState icon="zap" title="No workflows yet" message="Start with a welcome message or an after-hours reply." />
                  ) : (
                    <div className="card-grid">
                      {d.workflows.map((w) => (
                        <WorkflowCard
                          key={w.id}
                          workflow={w}
                          canManage={canManage}
                          onToggle={async (enabled) => {
                            if (await run(() => automationService.toggle(actor, w.id, enabled), enabled ? "Workflow on." : "Workflow off.")) await resource.reload();
                          }}
                          onEdit={() => setEditing(w)}
                          onDelete={() =>
                            setConfirm({
                              title: `Delete "${w.name}"?`,
                              message: "The workflow stops immediately. Its run history is kept.",
                              confirmLabel: "Delete",
                              destructive: true,
                              onConfirm: async () => {
                                if (await run(() => automationService.remove(actor, w.id), "Workflow deleted.")) await resource.reload();
                              },
                            })
                          }
                        />
                      ))}
                    </div>
                  )}
                </div>
              )}
              {tab === "keywords" && (
                <KeywordActionsPanel actor={actor} actions={d.keywordActions} savedReplies={d.savedReplies} canManage={canManage} onChanged={resource.reload} />
              )}
              {tab === "default" && (
                <DefaultActionPanel
                  key={JSON.stringify(d.defaultAction)}
                  value={d.defaultAction}
                  canManage={canManage}
                  onSave={async (value) => {
                    await automationService.saveDefaultAction(actor, value);
                    await resource.reload();
                  }}
                />
              )}
              {tab === "history" && (
                <DataTable<WorkflowRun>
                  caption="Workflow runs"
                  rows={d.runs}
                  rowKey={(r) => r.id}
                  columns={[
                    { key: "at", header: "When", render: (r) => formatDateTime(r.at) },
                    { key: "wf", header: "Workflow", render: (r) => r.workflowName },
                    { key: "contact", header: "Contact", render: (r) => r.contactName },
                    {
                      key: "result",
                      header: "Result",
                      render: (r) => <Badge tone={r.result === "success" ? "success" : r.result === "failed" ? "danger" : "neutral"}>{r.result === "success" ? "Sent" : r.result === "failed" ? "Failed" : "Skipped"}</Badge>,
                    },
                    { key: "detail", header: "Details", render: (r) => <span className="cell-note">{r.detail}</span> },
                  ]}
                />
              )}
              {tab === "safety" && (
                <ul className="checklist safety-list">
                  {[
                    ["Loop prevention", "Each rule replies to the same contact at most once every 24 hours, and auto-replies never trigger other auto-replies."],
                    ["Consent checks", "Opted-out contacts are skipped. Automated messages outside the 24-hour window use approved templates only."],
                    ["Rate limits", "Automated sends share your number's messaging limit and are queued with campaigns."],
                    ["One active greeting", "Only one welcome and one business-hours rule can be on at a time, so customers never get two greetings."],
                  ].map(([title, detail]) => (
                    <li key={title}>
                      <span className="checklist-icon" aria-hidden="true">
                        <Icon name="shield" className="btn-icon" />
                      </span>
                      <span>
                        <span className="checklist-title">{title}</span>
                        <span className="checklist-detail">{detail}</span>
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </>
          )}
        </ResourceView>
      </section>
      <WorkflowFormModal
        open={editing !== null}
        workflow={editing === "new" ? null : editing}
        agents={teamService.listActiveMembers().filter((m) => m.role === "agent" || m.role === "admin")}
        onClose={() => setEditing(null)}
        onSave={async (input) => {
          await automationService.save(actor, input, editing === "new" ? undefined : editing?.id);
          await resource.reload();
        }}
      />
      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}
