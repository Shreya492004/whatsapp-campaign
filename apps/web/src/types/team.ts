import type { Role } from "./roles";

export type MemberStatus = "active" | "deactivated";

export interface Member {
  id: string;
  name: string;
  email: string;
  role: Role;
  status: MemberStatus;
  joinedAt: string;
  lastLoginAt: string | null;
}

export type InvitationStatus = "pending" | "expired" | "revoked" | "accepted";

export interface Invitation {
  id: string;
  email: string;
  role: Role;
  invitedBy: string;
  sentAt: string;
  expiresAt: string;
  status: InvitationStatus;
}

export interface AuditEntry {
  id: string;
  actor: string;
  action: string;
  /** Module the entry belongs to, e.g. "team", "whatsapp", "campaigns". */
  resource?: string;
  at: string;
}

/** The signed-in user performing actions. */
export interface Actor {
  id: string;
  name: string;
  role: Role;
}

export interface TeamSnapshot {
  members: Member[];
  invitations: Invitation[];
  audit: AuditEntry[];
  seatLimit: number;
  seatsUsed: number;
  planName: string;
}
