import { Badge, type BadgeTone } from "../../../components/common/Badge";
import { ROLE_LABELS, type Role } from "../../../types/roles";
import type { InvitationStatus, MemberStatus } from "../../../types/team";

export function RoleBadge({ role }: { role: Role }) {
  return <Badge tone={role === "owner" || role === "admin" ? "brand" : "neutral"}>{ROLE_LABELS[role]}</Badge>;
}

const memberTone: Record<MemberStatus, BadgeTone> = { active: "success", deactivated: "neutral" };

export function MemberStatusBadge({ status }: { status: MemberStatus }) {
  return <Badge tone={memberTone[status]}>{status === "active" ? "Active" : "Deactivated"}</Badge>;
}

const invitationTone: Record<InvitationStatus, BadgeTone> = {
  pending: "warning",
  expired: "danger",
  revoked: "neutral",
  accepted: "success",
};

const invitationLabel: Record<InvitationStatus, string> = {
  pending: "Pending",
  expired: "Expired",
  revoked: "Revoked",
  accepted: "Accepted",
};

export function InvitationStatusBadge({ status }: { status: InvitationStatus }) {
  return <Badge tone={invitationTone[status]}>{invitationLabel[status]}</Badge>;
}
