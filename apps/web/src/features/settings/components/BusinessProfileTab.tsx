import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { SelectField, TextAreaField, TextField } from "../../../components/common/Fields";
import { ResourceView } from "../../../components/common/ResourceView";
import { useAction } from "../../../hooks/useAction";
import { useResource } from "../../../hooks/useResource";
import { settingsService } from "../../../services/settingsService";
import type { BusinessProfile } from "../../../types/settings";
import type { Actor } from "../../../types/team";
import { TIMEZONES } from "../timezones";
import { ImageUpload } from "./ImageUpload";

export function BusinessProfileTab({ actor }: { actor: Actor }) {
  const resource = useResource(() => settingsService.business(actor), [actor]);
  return <ResourceView resource={resource}>{(data) => <Form actor={actor} initial={data} />}</ResourceView>;
}

function Form({ actor, initial }: { actor: Actor; initial: BusinessProfile }) {
  const run = useAction();
  const [p, setP] = useState(initial);
  const [saving, setSaving] = useState(false);
  const set = (patch: Partial<BusinessProfile>) => setP({ ...p, ...patch });

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    await run(() => settingsService.saveBusiness(actor, p), "Business profile saved.");
    setSaving(false);
  }

  return (
    <form className="panel form settings-form" onSubmit={submit}>
      <ImageUpload label="Logo" value={p.logoDataUrl} onChange={(logoDataUrl) => set({ logoDataUrl })} />
      <div className="form-grid">
        <TextField label="Organization name" value={p.name} onChange={(e) => set({ name: e.target.value })} />
        <TextField label="Business email" type="email" value={p.email} onChange={(e) => set({ email: e.target.value })} />
        <TextField label="Business phone" type="tel" value={p.phone} onChange={(e) => set({ phone: e.target.value })} />
        <SelectField label="Timezone" value={p.timezone} onChange={(e) => set({ timezone: e.target.value })} options={TIMEZONES.map((t) => ({ value: t, label: t }))} hint="Used for business hours and scheduled campaigns." />
      </div>
      <TextAreaField label="Address" rows={2} value={p.address} onChange={(e) => set({ address: e.target.value })} />
      <div className="form-actions">
        <Button type="submit" variant="primary" loading={saving}>
          Save changes
        </Button>
      </div>
    </form>
  );
}
