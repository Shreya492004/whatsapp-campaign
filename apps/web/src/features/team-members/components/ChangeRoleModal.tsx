import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { Modal } from "../../../components/common/Modal";
import type { Role } from "../../../types/roles";
import type { Member } from "../../../types/team";
import { RoleSelector } from "./RoleSelector";

interface ChangeRoleModalProps {
  member: Member | null;
  roles: Role[];
  onClose: () => void;
  onSave: (member: Member, role: Role) => Promise<void>;
}

export function ChangeRoleModal({ member, roles, onClose, onSave }: ChangeRoleModalProps) {
  return (
    <Modal
      open={member !== null}
      title={member ? `Change ${member.name}'s role` : ""}
      description="The new permissions apply the next time they load the workspace."
      onClose={onClose}
    >
      {member && <ChangeRoleForm member={member} roles={roles} onClose={onClose} onSave={onSave} />}
    </Modal>
  );
}

function ChangeRoleForm({
  member,
  roles,
  onClose,
  onSave,
}: Omit<ChangeRoleModalProps, "member"> & { member: Member }) {
  const [role, setRole] = useState<Role>(member.role);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave(member, role);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Couldn't change the role.");
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="form" onSubmit={submit}>
      <RoleSelector name="change-role" roles={roles} value={role} onChange={setRole} />
      {error && (
        <p className="alert alert-danger" role="alert">
          {error}
        </p>
      )}
      <div className="modal-footer">
        <Button variant="ghost" onClick={onClose} disabled={saving}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" loading={saving} disabled={role === member.role}>
          Save role
        </Button>
      </div>
    </form>
  );
}
