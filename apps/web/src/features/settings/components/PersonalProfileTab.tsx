import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { TextField } from "../../../components/common/Fields";
import { ResourceView } from "../../../components/common/ResourceView";
import { useAction } from "../../../hooks/useAction";
import { useResource } from "../../../hooks/useResource";
import { settingsService } from "../../../services/settingsService";
import type { PersonalProfile } from "../../../types/settings";
import type { Actor } from "../../../types/team";
import { ImageUpload } from "./ImageUpload";

export function PersonalProfileTab({ actor }: { actor: Actor }) {
  const resource = useResource(() => settingsService.profile(actor), [actor]);
  return <ResourceView resource={resource}>{(data) => <Form actor={actor} initial={data} />}</ResourceView>;
}

function Form({ actor, initial }: { actor: Actor; initial: PersonalProfile }) {
  const run = useAction();
  const [p, setP] = useState(initial);
  const [saving, setSaving] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSaving(true);
    await run(() => settingsService.saveProfile(actor, p), "Profile saved.");
    setSaving(false);
  }

  return (
    <form className="panel form settings-form" onSubmit={submit}>
      <ImageUpload label="Profile photo" value={p.photoDataUrl} onChange={(photoDataUrl) => setP({ ...p, photoDataUrl })} />
      <div className="form-grid">
        <TextField label="Full name" value={p.name} onChange={(e) => setP({ ...p, name: e.target.value })} />
        <TextField label="Email" type="email" value={p.email} disabled hint="Changing your login email needs verification; contact your admin." />
      </div>
      <div className="form-actions">
        <Button type="submit" variant="primary" loading={saving}>
          Save profile
        </Button>
      </div>
    </form>
  );
}
