import { useNavigate } from "react-router";
import { Button } from "../../components/common/Button";
import { EmptyState } from "../../components/common/EmptyState";
import { Switch } from "../../components/common/Fields";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { hasPermission } from "../../config/permissions";
import { useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { templatesService } from "../../services/templatesService";
import { describeDelay, sequenceLookups, sequencesService } from "../../services/sequencesService";
import type { Actor } from "../../types/team";
import { formatRelative } from "../../utils/format";
import { entryLabel, resumeMessage } from "./sequenceMeta";
import "./sequences.css";

/** Drip sequences: timed template messages each enrolled contact receives in order. */
export function SequencesPage({ actor }: { actor: Actor }) {
  const resource = useResource(() => sequencesService.list(actor), [actor]);
  const run = useAction();
  const navigate = useNavigate();
  const canManage = hasPermission(actor.role, "campaigns:manage");

  if (!hasPermission(actor.role, "campaigns:view")) {
    return <EmptyState icon="lock" title="Sequences are restricted" message="Your role can't view campaigns." />;
  }

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "Campaigns", "Sequences"]}
        title="Sequences"
        description="Drip campaigns: contacts who join a tag or list get a series of template messages over days, one after another."
        actions={
          canManage && (
            <Button variant="primary" icon="plus" onClick={() => navigate("/app/sequences/new")}>
              New sequence
            </Button>
          )
        }
      />
      <ResourceView resource={resource} loadingLabel="Loading sequences…">
        {(rows) =>
          rows.length === 0 ? (
            <EmptyState
              icon="send"
              title="No sequences yet"
              message="Welcome new customers, follow up after a purchase or win back inactive ones, automatically."
              action={canManage ? <Button variant="primary" icon="plus" onClick={() => navigate("/app/sequences/new")}>New sequence</Button> : undefined}
            />
          ) : (
            <div className="stack">
              {rows.map((s) => (
                <article key={s.id} className={`panel seq-card${s.enabled ? "" : " is-off"}`}>
                  <header className="panel-head">
                    <div>
                      <span className="eyebrow">{entryLabel(s.entry, sequenceLookups().tags, sequenceLookups().segments)}</span>
                      <h2 className="panel-title">{s.name}</h2>
                    </div>
                    <div className="row">
                      <span className="muted-note">{s.enabled ? "Running" : "Paused"}</span>
                      <Switch
                        label={`${s.enabled ? "Pause" : "Start"} ${s.name}`}
                        checked={s.enabled}
                        disabled={!canManage}
                        onChange={async (on) => {
                          let caughtUp = 0;
                          const ok = await run(
                            async () => (caughtUp = await sequencesService.setEnabled(actor, s.id, on)),
                            () => (on ? resumeMessage("Sequence running. Matching contacts are enrolled.", caughtUp) : "Sequence paused."),
                          );
                          if (ok) await resource.reload();
                        }}
                      />
                    </div>
                  </header>

                  <ol className="seq-steps-mini">
                    {s.steps.map((step, i) => (
                      <li key={step.id}>
                        <span className="seq-step-num">{i + 1}</span>
                        <span>
                          <span className="mono">{templatesService.listApproved().find((t) => t.id === step.templateId)?.name ?? "deleted template"}</span>
                          <span className="muted-note">{describeDelay(step, i)}</span>
                        </span>
                        <span className="seq-step-count" title="Sent · waiting">
                          {s.stats.steps[i].sent} sent{s.stats.steps[i].waiting ? ` · ${s.stats.steps[i].waiting} waiting` : ""}
                        </span>
                      </li>
                    ))}
                  </ol>

                  <footer className="panel-foot">
                    <span className="muted-note">
                      {s.stats.enrolled} enrolled · {s.stats.active} in progress · {s.stats.completed} finished · {s.stats.exited} left early · edited {formatRelative(s.updatedAt)}
                    </span>
                    <Button size="sm" variant="secondary" onClick={() => navigate(`/app/sequences/${s.id}`)}>
                      {canManage ? "Open" : "View"}
                    </Button>
                  </footer>
                </article>
              ))}
            </div>
          )
        }
      </ResourceView>
    </div>
  );
}
