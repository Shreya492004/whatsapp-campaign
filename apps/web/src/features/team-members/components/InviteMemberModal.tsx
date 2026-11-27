import { useState, type FormEvent } from "react";
import { Button } from "../../../components/common/Button";
import { Modal } from "../../../components/common/Modal";
import type { Role } from "../../../types/roles";
import type { TeamSnapshot } from "../../../types/team";
import { isValidEmail, normalizeEmail } from "../../../utils/format";
import { RoleSelector } from "./RoleSelector";

interface InviteMemberModalProps {
  open: boolean;
  roles: Role[];
  data: TeamSnapshot;
  onClose: () => void;
  onInvite: (email: string, role: Role) => Promise<void>;
}

export function InviteMemberModal(props: InviteMemberModalProps) {
  return (
    <Modal
      open={props.open}
      title="Invite a team member"
      description="They get a single-use email link that expires in 7 days and join this organization with their own login."
      onClose={props.onClose}
    >
      {/* Mounted only while open, so the form resets each time. */}
      <InviteForm {...props} />
    </Modal>
  );
}

function InviteForm({ roles, data, onClose, onInvite }: InviteMemberModalProps) {
  const [email, setEmail] = useState("");
  const [role, setRole] = useState<Role>(roles[roles.length - 1] ?? "viewer");
  const [touched, setTouched] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [serverError, setServerError] = useState<string | null>(null);

  const normalized = normalizeEmail(email);
  const seatsFull = data.seatsUsed >= data.seatLimit;

  let emailError: string | null = null;
  if (!normalized) emailError = "Enter an email address.";
  else if (!isValidEmail(normalized)) emailError = "Enter a valid email address, like name@company.com.";
  else if (data.members.some((m) => m.email === normalized)) emailError = "This person is already a member.";
  else if (data.invitations.some((i) => i.email === normalized && i.status === "pending"))
    emailError = "A pending invitation already exists for this email.";

  async function submit(event: FormEvent) {
    event.preventDefault();
    setTouched(true);
    if (emailError || seatsFull) return;
    setSubmitting(true);
    setServerError(null);
    try {
      await onInvite(normalized, role);
      onClose();
    } catch (err) {
      setServerError(err instanceof Error ? err.message : "Couldn't send the invitation.");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <form className="form" onSubmit={submit} noValidate>
      {seatsFull && (
        <p className="alert alert-warning" role="alert">
          All {data.seatLimit} seats on the {data.planName} plan are in use. Free a seat or upgrade
          before inviting.
        </p>
      )}

      <label className="field">
        <span className="field-label">Work email</span>
        <input
          className="field-input"
          type="email"
          autoComplete="off"
          data-autofocus
          placeholder="name@company.com"
          value={email}
          aria-invalid={touched && emailError ? true : undefined}
          aria-describedby="invite-email-error"
          onChange={(event) => setEmail(event.target.value)}
          onBlur={() => setTouched(true)}
        />
        <span className="field-error" id="invite-email-error">
          {touched ? emailError : null}
        </span>
      </label>

      <RoleSelector name="invite-role" roles={roles} value={role} onChange={setRole} />

      {serverError && (
        <p className="alert alert-danger" role="alert">
          {serverError}
        </p>
      )}

      <div className="modal-footer">
        <Button variant="ghost" onClick={onClose} disabled={submitting}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" icon="mail" loading={submitting} disabled={seatsFull}>
          Send invitation
        </Button>
      </div>
    </form>
  );
}
