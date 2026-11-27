import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { SelectField } from "../../../components/common/Fields";
import { ResourceView } from "../../../components/common/ResourceView";
import { useAction } from "../../../hooks/useAction";
import { useResource } from "../../../hooks/useResource";
import { settingsService } from "../../../services/settingsService";
import type { Preferences } from "../../../types/settings";
import type { Actor } from "../../../types/team";
import { TIMEZONES } from "../timezones";

export function PreferencesTab({ actor }: { actor: Actor }) {
  const resource = useResource(() => settingsService.preferences(actor), [actor]);
  return <ResourceView resource={resource}>{(data) => <Form actor={actor} initial={data} />}</ResourceView>;
}

function Form({ actor, initial }: { actor: Actor; initial: Preferences }) {
  const run = useAction();
  const [p, setP] = useState(initial);
  const [saving, setSaving] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    await run(() => settingsService.savePreferences(actor, p), "Preferences saved.");
    setSaving(false);
  }

  return (
    <form className="panel form settings-form" onSubmit={submit}>
      <div className="form-grid">
        <SelectField label="Your timezone" value={p.timezone} onChange={(e) => setP({ ...p, timezone: e.target.value })} options={TIMEZONES.map((t) => ({ value: t, label: t }))} />
        <SelectField
          label="Date format"
          value={p.dateFormat}
          onChange={(e) => setP({ ...p, dateFormat: e.target.value as Preferences["dateFormat"] })}
          options={[
            { value: "DD/MM/YYYY", label: "DD/MM/YYYY" },
            { value: "MM/DD/YYYY", label: "MM/DD/YYYY" },
            { value: "YYYY-MM-DD", label: "YYYY-MM-DD" },
          ]}
        />
        <SelectField
          label="Time format"
          value={p.timeFormat}
          onChange={(e) => setP({ ...p, timeFormat: e.target.value as Preferences["timeFormat"] })}
          options={[
            { value: "12h", label: "12-hour (2:30 PM)" },
            { value: "24h", label: "24-hour (14:30)" },
          ]}
        />
        <SelectField label="Language" value={p.language} disabled hint="More languages are planned." onChange={() => undefined} options={[{ value: "en", label: "English" }]} />
      </div>
      <div className="form-actions">
        <Button type="submit" variant="primary" loading={saving}>
          Save preferences
        </Button>
      </div>
    </form>
  );
}
