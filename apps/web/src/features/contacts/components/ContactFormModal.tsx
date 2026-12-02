import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { SelectField, TextField } from "../../../components/common/Fields";
import { AttributePicker } from "./AttributePicker";
import { TagPicker } from "./TagPicker";
import { Modal } from "../../../components/common/Modal";
import { errorMessage } from "../../../hooks/useAction";
import type { Contact, ContactInput, CustomField, CustomFieldType, Tag } from "../../../types/contacts";

interface ContactFormModalProps {
  open: boolean;
  contact: Contact | null;
  tags: Tag[];
  customFields: CustomField[];
  onClose: () => void;
  onSave: (input: ContactInput) => Promise<void>;
  /** Creates a tag from inside the form; the new tag is selected straight away. */
  onCreateTag: (name: string) => Promise<Tag>;
  /** Creates a custom attribute from inside the form. */
  onCreateField: (label: string, type: CustomFieldType) => Promise<CustomField>;
}

export function ContactFormModal(props: ContactFormModalProps) {
  return (
    <Modal
      open={props.open}
      title={props.contact ? `Edit ${props.contact.name}` : "Add contact"}
      description="Only message people who have agreed to hear from you on WhatsApp."
      onClose={props.onClose}
    >
      <ContactForm {...props} />
    </Modal>
  );
}

function ContactForm({ contact, tags, customFields, onClose, onSave, onCreateTag, onCreateField }: ContactFormModalProps) {
  const [tagList, setTagList] = useState(tags);
  const [fieldList, setFieldList] = useState(customFields);
  const [input, setInput] = useState<ContactInput>({
    name: contact?.name ?? "",
    phone: contact?.phone ?? "",
    email: contact?.email ?? "",
    tagIds: contact?.tagIds ?? [],
    fields: { ...(contact?.fields ?? {}) },
    consent: contact?.consent ?? "opted_in",
    consentSource: "",
  });
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const set = (patch: Partial<ContactInput>) => setInput((i) => ({ ...i, ...patch }));
  const consentChanged = !contact || contact.consent !== input.consent;

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (consentChanged && input.consent !== "unknown" && !input.consentSource.trim()) {
      setError("Record where consent came from (for example \"Website form\").");
      return;
    }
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

  return (
    <form className="form" onSubmit={submit} noValidate>
      <div className="form-grid">
        <TextField label="Name" value={input.name} onChange={(e) => set({ name: e.target.value })} required data-autofocus />
        <TextField
          label="Phone with country code"
          type="tel"
          placeholder="+91 98765 43210"
          value={input.phone}
          onChange={(e) => set({ phone: e.target.value })}
          required
        />
        <TextField label="Email (optional)" type="email" value={input.email} onChange={(e) => set({ email: e.target.value })} />
      </div>

      <TagPicker
        tags={tagList}
        value={input.tagIds}
        canCreate
        onChange={(tagIds) => set({ tagIds })}
        onCreate={async (name) => {
          const tag = await onCreateTag(name);
          setTagList((list) => (list.some((t) => t.id === tag.id) ? list : [...list, tag]));
          return tag;
        }}
      />

      <AttributePicker
        fields={fieldList}
        values={input.fields}
        onChange={(fields) => set({ fields })}
        onCreate={async (label, type) => {
          const field = await onCreateField(label, type);
          setFieldList((list) => [...list, field]);
          return field;
        }}
      />

      <div className="form-grid">
        <SelectField
          label="WhatsApp consent"
          value={input.consent}
          onChange={(e) => set({ consent: e.target.value as ContactInput["consent"] })}
          options={[
            { value: "opted_in", label: "Opted in" },
            { value: "opted_out", label: "Opted out" },
            { value: "unknown", label: "No consent recorded" },
          ]}
          hint={input.consent === "unknown" ? "Contacts without consent are excluded from campaigns." : undefined}
        />
        {consentChanged && input.consent !== "unknown" && (
          <TextField
            label="Consent source"
            placeholder="Website form, in-store sign-up…"
            value={input.consentSource}
            onChange={(e) => set({ consentSource: e.target.value })}
            hint="Stored with a timestamp as your opt-in record."
          />
        )}
      </div>

      {error && (
        <p className="alert alert-danger" role="alert">
          {error}
        </p>
      )}
      <div className="modal-footer">
        <Button variant="ghost" onClick={onClose} disabled={saving}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={saving}>
          {contact ? "Save changes" : "Add contact"}
        </Button>
      </div>
    </form>
  );
}
