import { useState } from "react";
import { Button } from "../../../components/common/Button";
import { ResourceView } from "../../../components/common/ResourceView";
import { useAction } from "../../../hooks/useAction";
import { useResource } from "../../../hooks/useResource";
import { settingsService } from "../../../services/settingsService";
import type { NotificationKind, NotificationPrefs } from "../../../types/settings";
import type { Actor } from "../../../types/team";

const KINDS: [NotificationKind, string, string][] = [
  ["campaign", "Campaigns", "When a campaign finishes or is scheduled"],
  ["failed_messages", "Failed messages", "When messages in a campaign fail to deliver"],
  ["invitation", "Invitations", "When someone accepts or an invitation expires"],
  ["billing", "Billing", "Payments, renewals and failed payments"],
  ["system", "System alerts", "WhatsApp connection problems and maintenance"],
];

export function NotificationPrefsTab({ actor }: { actor: Actor }) {
  const resource = useResource(() => settingsService.notificationPrefs(actor), [actor]);
  return <ResourceView resource={resource}>{(data) => <Form actor={actor} initial={data} />}</ResourceView>;
}

function Form({ actor, initial }: { actor: Actor; initial: NotificationPrefs }) {
  const run = useAction();
  const [prefs, setPrefs] = useState(initial);
  const toggle = (kind: NotificationKind, channel: "inApp" | "email") =>
    setPrefs({ ...prefs, [kind]: { ...prefs[kind], [channel]: !prefs[kind][channel] } });

  return (
    <section className="panel stack">
      <div className="table-wrap">
        <table className="data-table">
          <thead>
            <tr>
              <th scope="col">Notification</th>
              <th scope="col">In app</th>
              <th scope="col">Email</th>
            </tr>
          </thead>
          <tbody>
            {KINDS.map(([kind, label, description]) => (
              <tr key={kind}>
                <td>
                  <div className="member-name">{label}</div>
                  <div className="member-email">{description}</div>
                </td>
                <td>
                  <input type="checkbox" aria-label={`${label} in app`} checked={prefs[kind].inApp} onChange={() => toggle(kind, "inApp")} />
                </td>
                <td>
                  <input type="checkbox" aria-label={`${label} by email`} checked={prefs[kind].email} onChange={() => toggle(kind, "email")} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="form-actions">
        <Button variant="primary" onClick={() => run(() => settingsService.saveNotificationPrefs(actor, prefs), "Notification settings saved.")}>
          Save
        </Button>
      </div>
    </section>
  );
}
