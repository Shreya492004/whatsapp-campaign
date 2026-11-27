import { useState, type FormEvent } from "react";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { Switch, TextField } from "../../../components/common/Fields";
import { ResourceView } from "../../../components/common/ResourceView";
import { useAction } from "../../../hooks/useAction";
import { useResource } from "../../../hooks/useResource";
import { settingsService } from "../../../services/settingsService";
import type { Actor } from "../../../types/team";
import { formatRelative } from "../../../utils/format";

export function SecurityTab({ actor }: { actor: Actor }) {
  const sessions = useResource(() => settingsService.sessions(), []);
  const run = useAction();
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [confirmNext, setConfirmNext] = useState("");
  const [saving, setSaving] = useState(false);
  const mismatch = confirmNext.length > 0 && next !== confirmNext;

  async function changePassword(e: FormEvent) {
    e.preventDefault();
    if (mismatch) return;
    setSaving(true);
    if (await run(() => settingsService.changePassword(actor, current, next), "Password changed. Other sessions were signed out.")) {
      setCurrent("");
      setNext("");
      setConfirmNext("");
    }
    setSaving(false);
  }

  return (
    <div className="stack-lg">
      <form className="panel form settings-form" onSubmit={changePassword}>
        <h2 className="panel-title">Change password</h2>
        <div className="form-grid">
          <TextField label="Current password" type="password" autoComplete="current-password" value={current} onChange={(e) => setCurrent(e.target.value)} />
          <span />
          <TextField label="New password" type="password" autoComplete="new-password" value={next} hint="At least 10 characters." onChange={(e) => setNext(e.target.value)} />
          <TextField label="Confirm new password" type="password" autoComplete="new-password" value={confirmNext} error={mismatch ? "Passwords don't match." : null} onChange={(e) => setConfirmNext(e.target.value)} />
        </div>
        <div className="form-actions">
          <Button type="submit" variant="primary" loading={saving} disabled={!next || mismatch}>
            Change password
          </Button>
        </div>
      </form>

      <section className="panel stack">
        <div className="panel-bar">
          <div>
            <h2 className="panel-title">Two-factor authentication</h2>
            <p className="muted-note">Recommended for owners. Coming soon.</p>
          </div>
          <Switch label="Two-factor authentication" checked={false} disabled onChange={() => undefined} />
        </div>
      </section>

      <section className="panel stack">
        <div className="panel-bar">
          <h2 className="panel-title">Active sessions</h2>
          <Button size="sm" variant="secondary" onClick={async () => { if (await run(() => settingsService.revokeSession(actor, "others"), "Signed out other sessions.")) await sessions.reload(); }}>
            Sign out all other sessions
          </Button>
        </div>
        <ResourceView resource={sessions}>
          {(list) => (
            <ul className="item-list">
              {list.map((s) => (
                <li key={s.id}>
                  <span>
                    <strong>{s.device}</strong> <span className="muted-note">· {s.location} · active {formatRelative(s.lastActiveAt)}</span>
                  </span>
                  {s.current ? (
                    <Badge tone="success">This device</Badge>
                  ) : (
                    <Button size="sm" variant="ghost" onClick={async () => { if (await run(() => settingsService.revokeSession(actor, s.id), "Session signed out.")) await sessions.reload(); }}>
                      Sign out
                    </Button>
                  )}
                </li>
              ))}
            </ul>
          )}
        </ResourceView>
      </section>
    </div>
  );
}
