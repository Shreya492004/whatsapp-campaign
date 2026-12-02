import { useState, type FormEvent } from "react";
import { Badge } from "../../components/common/Badge";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { EmptyState } from "../../components/common/EmptyState";
import { Checkbox, SelectField, Switch, TextAreaField, TextField } from "../../components/common/Fields";
import { Modal } from "../../components/common/Modal";
import { PageHeader } from "../../components/common/PageHeader";
import { ResourceView } from "../../components/common/ResourceView";
import { Tabs } from "../../components/common/Tabs";
import { useToast } from "../../components/common/Toast";
import { hasPermission } from "../../config/permissions";
import { errorMessage, useAction } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { describeCondition, describeTarget, routingLookups, routingService, type RoutingSnapshot, type RuleInput } from "../../services/routingService";
import type { RoutingCondition, RoutingDecision, RoutingRule, RoutingTarget, Team } from "../../types/routing";
import type { Actor } from "../../types/team";
import "./routing.css";

type TabId = "rules" | "teams" | "settings" | "test";

/** Teams and the rules that assign new conversations to them. */
export function RoutingPage({ actor }: { actor: Actor }) {
  const resource = useResource(() => routingService.snapshot(actor), [actor]);
  const run = useAction();
  const toast = useToast();
  const [tab, setTab] = useState<TabId>("rules");
  const [editingRule, setEditingRule] = useState<RoutingRule | "new" | null>(null);
  const [editingTeam, setEditingTeam] = useState<Team | "new" | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const canManage = hasPermission(actor.role, "automation:manage");

  if (!hasPermission(actor.role, "automation:view")) {
    return <EmptyState icon="lock" title="Routing is restricted" message="Your role can't manage routing." />;
  }

  const data = resource.data;
  const reload = resource.reload;

  return (
    <div className="module-page">
      <PageHeader
        breadcrumbs={["Workspace", "Team Inbox", "Routing"]}
        title="Routing"
        description="Decide who gets each new conversation: by keyword, tag or contact field, shared across a team by turns or by workload."
        actions={
          canManage &&
          data &&
          data.unassignedOpen > 0 && (
            <Button
              variant="secondary"
              icon="refresh"
              onClick={async () => {
                let result = { assigned: 0, left: 0 };
                if (await run(async () => (result = await routingService.routeUnassigned(actor)))) {
                  await reload();
                  toast(
                    `Routed ${result.assigned} conversation${result.assigned === 1 ? "" : "s"}.` +
                      (result.left ? ` ${result.left} stayed unassigned because every matching agent is at the limit.` : ""),
                  );
                }
              }}
            >
              Route {data.unassignedOpen} unassigned now
            </Button>
          )
        }
      />
      <Tabs
        label="Routing sections"
        active={tab}
        onChange={setTab}
        tabs={[
          { id: "rules", label: "Rules", count: data?.rules.length },
          { id: "teams", label: "Teams", count: data?.teams.length },
          { id: "settings", label: "Limits & fallback" },
          { id: "test", label: "Test routing" },
        ]}
      />
      <section className="tab-panel" role="tabpanel" id={`panel-${tab}`} aria-labelledby={`tab-${tab}`}>
        <ResourceView resource={resource} loadingLabel="Loading routing…">
          {(d) => (
            <>
              {tab === "rules" && (
                <div className="stack">
                  <div className="panel-bar">
                    <p className="muted-note">Checked top to bottom when a conversation starts. The first matching rule assigns it; if none match, the fallback team gets it.</p>
                    {canManage && (
                      <Button variant="primary" icon="plus" disabled={d.teams.length === 0 && d.agents.length === 0} onClick={() => setEditingRule("new")}>
                        New rule
                      </Button>
                    )}
                  </div>
                  {d.rules.length === 0 ? (
                    <EmptyState icon="users" title="No routing rules" message="Without rules, new conversations go to the fallback team or stay unassigned." />
                  ) : (
                    <ol className="route-list">
                      {d.rules.map((r, i) => (
                        <li key={r.id} className={`route-item${r.enabled ? "" : " is-off"}`}>
                          <span className="rule-position">{i + 1}</span>
                          <div className="route-copy">
                            <span className="member-name">{r.name}</span>
                            <span className="muted-note">
                              <strong>If</strong> {describeCondition(r.condition)} <strong>→</strong> {describeTarget(r.target)}
                            </span>
                          </div>
                          <span className="muted-note">{r.matched} routed</span>
                          <Switch
                            label={`Rule ${r.name}`}
                            checked={r.enabled}
                            disabled={!canManage}
                            onChange={async (on) => {
                              if (await run(() => routingService.toggleRule(actor, r.id, on))) await reload();
                            }}
                          />
                          {canManage && (
                            <span className="row">
                              <Button size="sm" variant="ghost" aria-label={`Move ${r.name} up`} disabled={i === 0} onClick={async () => (await run(() => routingService.moveRule(actor, r.id, -1))) && reload()}>
                                ↑
                              </Button>
                              <Button size="sm" variant="ghost" aria-label={`Move ${r.name} down`} disabled={i === d.rules.length - 1} onClick={async () => (await run(() => routingService.moveRule(actor, r.id, 1))) && reload()}>
                                ↓
                              </Button>
                              <Button size="sm" variant="secondary" icon="edit" onClick={() => setEditingRule(r)}>
                                Edit
                              </Button>
                              <Button
                                size="sm"
                                variant="ghost"
                                icon="trash"
                                aria-label={`Delete ${r.name}`}
                                onClick={() =>
                                  setConfirm({
                                    title: `Delete "${r.name}"?`,
                                    message: "New conversations will skip this rule. Conversations already assigned keep their agent.",
                                    confirmLabel: "Delete",
                                    destructive: true,
                                    onConfirm: async () => {
                                      if (await run(() => routingService.removeRule(actor, r.id), "Rule deleted.")) await reload();
                                    },
                                  })
                                }
                              />
                            </span>
                          )}
                        </li>
                      ))}
                    </ol>
                  )}
                </div>
              )}

              {tab === "teams" && (
                <div className="stack">
                  <div className="panel-bar">
                    <p className="muted-note">Group the people who share a kind of work. A person can be in several teams.</p>
                    {canManage && (
                      <Button variant="primary" icon="plus" onClick={() => setEditingTeam("new")}>
                        New team
                      </Button>
                    )}
                  </div>
                  {d.teams.length === 0 ? (
                    <EmptyState icon="users" title="No teams yet" message="Create a team such as Sales or Support, then route conversations to it." />
                  ) : (
                    <div className="card-grid">
                      {d.teams.map((t) => (
                        <article key={t.id} className="panel team-card">
                          <header className="panel-head">
                            <h2 className="panel-title">{t.name}</h2>
                            {d.settings.fallbackTeamId === t.id && <Badge tone="brand">Fallback</Badge>}
                          </header>
                          <ul className="team-members">
                            {t.memberIds.map((id) => {
                              const m = d.agents.find((a) => a.id === id);
                              const load = d.loads[id] ?? 0;
                              const full = d.settings.maxOpenPerAgent !== null && load >= d.settings.maxOpenPerAgent;
                              return (
                                <li key={id}>
                                  <span>{m?.name ?? "Inactive member"}</span>
                                  <span className={`muted-note${full ? " load-full" : ""}`}>
                                    {load} open{d.settings.maxOpenPerAgent !== null ? ` / ${d.settings.maxOpenPerAgent}` : ""}
                                  </span>
                                </li>
                              );
                            })}
                          </ul>
                          {canManage && (
                            <footer className="panel-foot">
                              <span />
                              <span className="row">
                                <Button size="sm" variant="ghost" onClick={() => setEditingTeam(t)}>
                                  Edit
                                </Button>
                                <Button
                                  size="sm"
                                  variant="ghost"
                                  className="btn-text-danger"
                                  onClick={() =>
                                    setConfirm({
                                      title: `Delete team "${t.name}"?`,
                                      message: "Its members keep their accounts and conversations.",
                                      confirmLabel: "Delete",
                                      destructive: true,
                                      onConfirm: async () => {
                                        if (await run(() => routingService.removeTeam(actor, t.id), "Team deleted.")) await reload();
                                      },
                                    })
                                  }
                                >
                                  Delete
                                </Button>
                              </span>
                            </footer>
                          )}
                        </article>
                      ))}
                    </div>
                  )}
                </div>
              )}

              {tab === "settings" && <SettingsForm key={JSON.stringify(d.settings)} actor={actor} data={d} canManage={canManage} onSaved={reload} />}
              {tab === "test" && <Tester data={d} />}
            </>
          )}
        </ResourceView>
      </section>

      <Modal open={editingRule !== null} title={editingRule && editingRule !== "new" ? `Edit "${editingRule.name}"` : "New routing rule"} onClose={() => setEditingRule(null)} variant="wide">
        {data && (
          <RuleForm
            rule={editingRule === "new" ? null : editingRule}
            data={data}
            onClose={() => setEditingRule(null)}
            onSave={async (input) => {
              await routingService.saveRule(actor, input, editingRule === "new" ? undefined : editingRule?.id);
              await reload();
            }}
          />
        )}
      </Modal>
      <Modal open={editingTeam !== null} title={editingTeam && editingTeam !== "new" ? `Edit ${editingTeam.name}` : "New team"} onClose={() => setEditingTeam(null)}>
        {data && (
          <TeamForm
            team={editingTeam === "new" ? null : editingTeam}
            data={data}
            onClose={() => setEditingTeam(null)}
            onSave={async (input) => {
              await routingService.saveTeam(actor, input, editingTeam === "new" ? undefined : editingTeam?.id);
              await reload();
            }}
          />
        )}
      </Modal>
      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}

function useSubmit<T>(onSave: (input: T) => Promise<void>, onClose: () => void) {
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function submit(e: FormEvent, input: T) {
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
  return { saving, error, submit };
}

function RuleForm({ rule, data, onClose, onSave }: { rule: RoutingRule | null; data: RoutingSnapshot; onClose: () => void; onSave: (input: RuleInput) => Promise<void> }) {
  const [name, setName] = useState(rule?.name ?? "");
  const [condition, setCondition] = useState<RoutingCondition>(rule?.condition ?? { kind: "keyword", keywords: [] });
  const [keywords, setKeywords] = useState(rule?.condition.kind === "keyword" ? rule.condition.keywords.join(", ") : "");
  const [target, setTarget] = useState<RoutingTarget>(rule?.target ?? (data.teams[0] ? { kind: "team", teamId: data.teams[0].id, strategy: "round_robin" } : { kind: "agent", memberId: data.agents[0]?.id ?? "" }));
  const { saving, error, submit } = useSubmit(onSave, onClose);
  const fields = routingLookups().fields;

  function setKind(kind: RoutingCondition["kind"]) {
    if (kind === "any") setCondition({ kind });
    else if (kind === "keyword") setCondition({ kind, keywords: keywords.split(",") });
    else if (kind === "tag") setCondition({ kind, tagId: routingLookups().tags[0]?.id ?? "" });
    else setCondition({ kind, key: fields[0]?.key ?? "", value: "" });
  }

  return (
    <form className="form" noValidate onSubmit={(e) => submit(e, { name, condition: condition.kind === "keyword" ? { kind: "keyword", keywords: keywords.split(",") } : condition, target })}>
      <TextField label="Rule name" placeholder="Bulk orders to Sales" value={name} data-autofocus onChange={(e) => setName(e.target.value)} />
      <div className="form-grid">
        <SelectField
          label="When"
          value={condition.kind}
          onChange={(e) => setKind(e.target.value as RoutingCondition["kind"])}
          options={[
            { value: "keyword", label: "The first message mentions a keyword" },
            { value: "field", label: "A contact field has a value", disabled: fields.length === 0 },
            { value: "tag", label: "The contact has a tag", disabled: routingLookups().tags.length === 0 },
            { value: "any", label: "Any new conversation" },
          ]}
        />
        {condition.kind === "keyword" && <TextField label="Keywords" hint="Separate with commas. Matches anywhere in the message." placeholder="price, bulk, quote" value={keywords} onChange={(e) => setKeywords(e.target.value)} />}
        {condition.kind === "tag" && <SelectField label="Tag" value={condition.tagId} onChange={(e) => setCondition({ kind: "tag", tagId: e.target.value })} options={routingLookups().tags.map((t) => ({ value: t.id, label: t.name }))} />}
        {condition.kind === "field" && (
          <>
            <SelectField label="Field" value={condition.key} onChange={(e) => setCondition({ ...condition, key: e.target.value })} options={fields.map((f) => ({ value: f.key, label: f.label }))} />
            <TextField label="Equals" hint="Ignores upper and lower case." value={condition.value} onChange={(e) => setCondition({ ...condition, value: e.target.value })} />
          </>
        )}
      </div>
      <div className="form-grid">
        <SelectField
          label="Assign to"
          value={target.kind}
          onChange={(e) => setTarget(e.target.value === "team" ? { kind: "team", teamId: data.teams[0]?.id ?? "", strategy: "round_robin" } : { kind: "agent", memberId: data.agents[0]?.id ?? "" })}
          options={[
            { value: "team", label: "A team", disabled: data.teams.length === 0 },
            { value: "agent", label: "A specific person" },
          ]}
        />
        {target.kind === "team" ? (
          <>
            <SelectField label="Team" value={target.teamId} onChange={(e) => setTarget({ ...target, teamId: e.target.value })} options={data.teams.map((t) => ({ value: t.id, label: t.name }))} />
            <SelectField
              label="Share conversations"
              className="span-2"
              value={target.strategy}
              onChange={(e) => setTarget({ ...target, strategy: e.target.value as "round_robin" | "least_busy" })}
              options={[
                { value: "round_robin", label: "Round robin: take turns in order" },
                { value: "least_busy", label: "Least busy: whoever has the fewest open chats" },
              ]}
            />
          </>
        ) : (
          <SelectField label="Person" value={target.memberId} onChange={(e) => setTarget({ kind: "agent", memberId: e.target.value })} options={data.agents.map((m) => ({ value: m.id, label: m.name }))} />
        )}
      </div>
      {error && <p className="alert alert-danger">{error}</p>}
      <div className="modal-footer">
        <Button type="button" variant="secondary" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={saving}>
          {rule ? "Save rule" : "Create rule"}
        </Button>
      </div>
    </form>
  );
}

function TeamForm({ team, data, onClose, onSave }: { team: Team | null; data: RoutingSnapshot; onClose: () => void; onSave: (input: { name: string; memberIds: string[] }) => Promise<void> }) {
  const [name, setName] = useState(team?.name ?? "");
  const [memberIds, setMemberIds] = useState<string[]>(team?.memberIds ?? []);
  const { saving, error, submit } = useSubmit(onSave, onClose);
  return (
    <form className="form" noValidate onSubmit={(e) => submit(e, { name, memberIds })}>
      <TextField label="Team name" placeholder="Support" value={name} data-autofocus onChange={(e) => setName(e.target.value)} />
      <fieldset className="fieldset">
        <legend className="field-label">Members</legend>
        <p className="muted-note">Owners, admins and agents can take conversations. Order matters for round robin.</p>
        {data.agents.map((m) => (
          <Checkbox
            key={m.id}
            label={m.name}
            description={`${m.role} · ${data.loads[m.id] ?? 0} open conversations`}
            checked={memberIds.includes(m.id)}
            onChange={(on) => setMemberIds(on ? [...memberIds, m.id] : memberIds.filter((x) => x !== m.id))}
          />
        ))}
      </fieldset>
      {error && <p className="alert alert-danger">{error}</p>}
      <div className="modal-footer">
        <Button type="button" variant="secondary" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={saving}>
          {team ? "Save team" : "Create team"}
        </Button>
      </div>
    </form>
  );
}

function SettingsForm({ actor, data, canManage, onSaved }: { actor: Actor; data: RoutingSnapshot; canManage: boolean; onSaved: () => Promise<void> }) {
  const [capOn, setCapOn] = useState(data.settings.maxOpenPerAgent !== null);
  const [cap, setCap] = useState(String(data.settings.maxOpenPerAgent ?? 8));
  const [fallback, setFallback] = useState(data.settings.fallbackTeamId ?? "");
  const run = useAction();
  return (
    <form
      className="panel form route-settings"
      noValidate
      onSubmit={async (e) => {
        e.preventDefault();
        if (await run(() => routingService.saveSettings(actor, { maxOpenPerAgent: capOn ? Math.round(Number(cap)) : null, fallbackTeamId: fallback || null }), "Routing settings saved.")) await onSaved();
      }}
    >
      <fieldset className="seq-fieldset" disabled={!canManage}>
        <Checkbox label="Limit open conversations per agent" description="Agents at the limit are skipped until they resolve some chats." checked={capOn} onChange={setCapOn} />
        {capOn && <TextField label="Maximum open conversations" type="number" min={1} max={500} value={cap} onChange={(e) => setCap(e.target.value)} />}
        <SelectField
          label="When no rule matches, or the matching team is full"
          value={fallback}
          onChange={(e) => setFallback(e.target.value)}
          options={[{ value: "", label: "Leave it unassigned for anyone to pick up" }, ...data.teams.map((t) => ({ value: t.id, label: `Give it to team ${t.name} (least busy)` }))]}
        />
      </fieldset>
      {canManage && (
        <div className="row">
          <Button type="submit" variant="primary">
            Save
          </Button>
        </div>
      )}
    </form>
  );
}

function Tester({ data }: { data: RoutingSnapshot }) {
  const [contactId, setContactId] = useState(routingLookups().contacts[0]?.id ?? "");
  const [message, setMessage] = useState("Hi, what's the price for a bulk order?");
  const [decision, setDecision] = useState<RoutingDecision | null>(null);
  const [error, setError] = useState<string | null>(null);
  const contact = routingLookups().contacts.find((c) => c.id === contactId);
  return (
    <div className="route-tester">
      <form
        className="panel form"
        onSubmit={(e) => {
          e.preventDefault();
          try {
            setError(null);
            setDecision(routingService.preview(contactId, message));
          } catch (err) {
            setError(errorMessage(err));
          }
        }}
      >
        <SelectField label="New conversation from" value={contactId} onChange={(e) => setContactId(e.target.value)} options={routingLookups().contacts.slice(0, 60).map((c) => ({ value: c.id, label: c.name }))} />
        {contact && (
          <p className="muted-note">
            {routingLookups().fields.map((f) => `${f.label}: ${contact.fields[f.key] || "—"}`).join(" · ")}
          </p>
        )}
        <TextAreaField label="First message" rows={3} value={message} onChange={(e) => setMessage(e.target.value)} />
        {error && <p className="alert alert-danger">{error}</p>}
        <div className="row">
          <Button type="submit" variant="primary" icon="play">
            Who gets it?
          </Button>
        </div>
        <p className="muted-note">A dry run: nothing is assigned and round-robin turns don't move.</p>
      </form>
      <div className="panel route-result" aria-live="polite">
        {decision ? (
          <>
            <h2 className="panel-title">{decision.memberId ? `→ ${data.agents.find((a) => a.id === decision.memberId)?.name}` : "→ Unassigned"}</h2>
            <p>{decision.reason}</p>
            <h3 className="section-heading">Workload right now</h3>
            <ul className="team-members">
              {decision.loads.map((l) => (
                <li key={l.memberId} className={l.memberId === decision.memberId ? "is-picked" : undefined}>
                  <span>{l.name}</span>
                  <span className={`muted-note${l.full ? " load-full" : ""}`}>
                    {l.open} open{l.full ? " · at limit" : ""}
                  </span>
                </li>
              ))}
            </ul>
          </>
        ) : (
          <p className="muted-note">Pick a contact and a message, then see which rule matches and who would be assigned.</p>
        )}
      </div>
    </div>
  );
}
