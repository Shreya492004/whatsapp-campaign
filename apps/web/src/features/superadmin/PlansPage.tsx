import { useState, type FormEvent } from "react";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { Checkbox, TextField } from "../../components/common/Fields";
import { Modal } from "../../components/common/Modal";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { useToast } from "../../components/common/Toast";
import { formatLimit, formatMoney } from "../../config/plans";
import { errorMessage } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { superAdminService } from "../../services/superAdminService";
import type { PlanDefinition } from "../../types/billing";
import { LIMIT_ROWS } from "../billing/components/PlanComparison";

/** Plans live in data (plans / plan_limits / plan_features), not hardcoded in the app (plan §7.6). */
export function PlansPage() {
  const resource = useResource(() => superAdminService.plans(), []);
  const [editing, setEditing] = useState<PlanDefinition | null>(null);

  return (
    <div className="module-page">
      <PageHeader breadcrumbs={["Super Admin", "Plans"]} title="Plans" description="Edit plan names, prices, limits and trials. Changes apply to every organization on that plan." />
      <ResourceView resource={resource}>
        {(plans) => (
          <div className="card-grid">
            {plans.map((p) => (
              <article key={p.id} className="panel stack-sm">
                <header className="panel-head">
                  <div>
                    <h2 className="panel-title">{p.name}</h2>
                    <p className="muted-note">{p.price ? `${formatMoney(p.price.monthly)}/mo · ${formatMoney(p.price.yearly)}/yr` : "Custom pricing"}</p>
                  </div>
                  {p.archived ? <Badge>Archived</Badge> : <Badge tone="success">Live</Badge>}
                </header>
                <ul className="item-list compact">
                  {LIMIT_ROWS.map((r) => (
                    <li key={r.key}>
                      <span>{r.label}</span>
                      <strong>{formatLimit(p.limits[r.key], r.unit)}</strong>
                    </li>
                  ))}
                  <li>
                    <span>Trial</span>
                    <strong>{p.trialDays ? `${p.trialDays} days` : "None"}</strong>
                  </li>
                </ul>
                <Button variant="secondary" onClick={() => setEditing(p)}>
                  Edit plan
                </Button>
              </article>
            ))}
          </div>
        )}
      </ResourceView>
      <Modal open={editing !== null} title={editing ? `Edit ${editing.name}` : ""} description="Leave a limit empty for Custom (unlimited by agreement)." onClose={() => setEditing(null)} variant="wide">
        {editing && (
          <PlanForm
            plan={editing}
            onClose={() => setEditing(null)}
            onSaved={async () => {
              await resource.reload();
            }}
          />
        )}
      </Modal>
    </div>
  );
}

function PlanForm({ plan, onClose, onSaved }: { plan: PlanDefinition; onClose: () => void; onSaved: () => Promise<void> }) {
  const toast = useToast();
  const [p, setP] = useState(plan);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const num = (v: string) => (v === "" ? null : Math.max(0, Number(v)));

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await superAdminService.savePlan(p);
      toast(`${p.name} plan saved.`);
      await onSaved();
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="form" onSubmit={submit} noValidate>
      <div className="form-grid">
        <TextField label="Plan name" value={p.name} onChange={(e) => setP({ ...p, name: e.target.value })} />
        <TextField label="Tagline" value={p.tagline} onChange={(e) => setP({ ...p, tagline: e.target.value })} />
        {p.price && (
          <>
            <TextField label="Monthly price" type="number" min={0} value={p.price.monthly} onChange={(e) => setP({ ...p, price: { ...p.price!, monthly: Number(e.target.value) } })} />
            <TextField label="Yearly price" type="number" min={0} value={p.price.yearly} onChange={(e) => setP({ ...p, price: { ...p.price!, yearly: Number(e.target.value) } })} />
          </>
        )}
        {LIMIT_ROWS.map((r) => (
          <TextField
            key={r.key}
            label={`${r.label}${r.unit ? ` (${r.unit.trim()})` : ""}`}
            type="number"
            min={0}
            placeholder="Custom"
            value={p.limits[r.key] ?? ""}
            onChange={(e) => setP({ ...p, limits: { ...p.limits, [r.key]: num(e.target.value) } })}
          />
        ))}
        <TextField label="Trial days" type="number" min={0} value={p.trialDays} onChange={(e) => setP({ ...p, trialDays: Number(e.target.value) })} />
        <TextField label="Display order" type="number" min={1} value={p.displayOrder} onChange={(e) => setP({ ...p, displayOrder: Number(e.target.value) })} />
      </div>
      <Checkbox
        checked={p.features.campaignScheduling}
        onChange={(v) => setP({ ...p, features: { ...p.features, campaignScheduling: v } })}
        label="Campaign scheduling included"
      />
      <Checkbox checked={p.archived} onChange={(v) => setP({ ...p, archived: v })} label="Archived" description="Hidden from pricing and upgrades. Existing subscribers keep it." />
      {error && (
        <p className="alert alert-danger" role="alert">
          {error}
        </p>
      )}
      <div className="modal-footer">
        <Button variant="ghost" onClick={onClose} disabled={busy}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={busy}>
          Save plan
        </Button>
      </div>
    </form>
  );
}
