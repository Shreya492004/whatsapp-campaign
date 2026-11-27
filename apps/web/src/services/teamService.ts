import { assignableRoles, canManageMember } from "../config/permissions";
import { ROLE_LABELS, type Role } from "../types/roles";
import type { Actor, Invitation, Member, MemberStatus, TeamSnapshot } from "../types/team";
import { normalizeEmail } from "../utils/format";
import { DAY } from "../utils/time";
import { currentPlan, delay, listAudit, newId, notify, now, recordAudit, requirePermission, requireQuota } from "./serviceUtils";
import { allTenants, db, saveNow, selectTenant } from "./store";

/**
 * Stand-in for /api/v1/organization-members and /api/v1/invitations. Runs the
 * checks the backend must run: role permission, seat quota, resource state.
 */

export const INVITATION_TTL_DAYS = 7;

function expireStaleInvitations() {
  const t = Date.now();
  db.invitations = db.invitations.map((invite) =>
    invite.status === "pending" && new Date(invite.expiresAt).getTime() <= t ? { ...invite, status: "expired" } : invite,
  );
}

/** Active memberships plus pending invitations hold a seat. */
export function seatsUsed(): number {
  const active = db.members.filter((m) => m.status === "active").length;
  const pending = db.invitations.filter((i) => i.status === "pending").length;
  return active + pending;
}

function requireSeat() {
  requireQuota(seatsUsed(), currentPlan().limits.teamMembers, "team member seats");
}

function findManageableMember(actor: Actor, memberId: string): Member {
  const member = db.members.find((m) => m.id === memberId);
  if (!member) throw new Error("This member no longer exists.");
  if (!canManageMember(actor, member)) throw new Error("You can't manage this member.");
  return member;
}

function findManageableInvite(actor: Actor, id: string): Invitation {
  const invite = db.invitations.find((i) => i.id === id);
  if (!invite) throw new Error("This invitation no longer exists.");
  if (!assignableRoles(actor.role).includes(invite.role)) throw new Error("You can't manage this invitation.");
  return invite;
}

export const teamService = {
  async list(actor: Actor): Promise<TeamSnapshot> {
    await delay();
    requirePermission(actor, "team:view");
    expireStaleInvitations();
    const plan = currentPlan();
    return {
      members: structuredClone(db.members),
      invitations: structuredClone(db.invitations),
      audit: listAudit("team"),
      seatLimit: plan.limits.teamMembers ?? Infinity,
      seatsUsed: seatsUsed(),
      planName: plan.name,
    };
  },

  /** Minimal member list for assignment pickers (no permission beyond membership). */
  listActiveMembers(): Member[] {
    return structuredClone(db.members.filter((m) => m.status === "active"));
  },

  async invite(actor: Actor, input: { email: string; role: Role }): Promise<void> {
    await delay();
    requirePermission(actor, "team:invite");
    const email = normalizeEmail(input.email);
    if (!assignableRoles(actor.role).includes(input.role)) {
      throw new Error(`You can't invite someone as ${ROLE_LABELS[input.role]}.`);
    }
    if (db.members.some((m) => m.email === email)) throw new Error("This person is already a member of the organization.");
    if (db.invitations.some((i) => i.email === email && i.status === "pending")) {
      throw new Error("A pending invitation already exists for this email.");
    }
    requireSeat();
    const t = Date.now();
    db.invitations = [
      {
        id: newId("i"),
        email,
        role: input.role,
        invitedBy: actor.name,
        sentAt: new Date(t).toISOString(),
        expiresAt: new Date(t + INVITATION_TTL_DAYS * DAY).toISOString(),
        status: "pending",
      },
      ...db.invitations,
    ];
    recordAudit(actor, "team", `invited ${email} as ${ROLE_LABELS[input.role]}`);
  },

  async resendInvitation(actor: Actor, invitationId: string): Promise<void> {
    await delay();
    requirePermission(actor, "team:invite");
    const invite = findManageableInvite(actor, invitationId);
    if (invite.status === "revoked" || invite.status === "accepted") throw new Error("This invitation can't be resent.");
    if (invite.status === "expired") requireSeat();
    const t = Date.now();
    db.invitations = db.invitations.map((i) =>
      i.id === invitationId
        ? { ...i, status: "pending", sentAt: new Date(t).toISOString(), expiresAt: new Date(t + INVITATION_TTL_DAYS * DAY).toISOString() }
        : i,
    );
    recordAudit(actor, "team", `resent the invitation to ${invite.email}`);
  },

  async revokeInvitation(actor: Actor, invitationId: string): Promise<void> {
    await delay();
    requirePermission(actor, "team:invite");
    const invite = findManageableInvite(actor, invitationId);
    if (invite.status !== "pending") throw new Error("Only pending invitations can be revoked.");
    db.invitations = db.invitations.map((i) => (i.id === invitationId ? { ...i, status: "revoked" } : i));
    recordAudit(actor, "team", `revoked the invitation to ${invite.email}`);
  },

  async changeRole(actor: Actor, memberId: string, role: Role): Promise<void> {
    await delay();
    requirePermission(actor, "team:manage");
    const member = findManageableMember(actor, memberId);
    if (!assignableRoles(actor.role).includes(role)) throw new Error(`You can't assign the ${ROLE_LABELS[role]} role.`);
    if (member.role === role) return;
    db.members = db.members.map((m) => (m.id === memberId ? { ...m, role } : m));
    recordAudit(actor, "team", `changed ${member.name}'s role from ${ROLE_LABELS[member.role]} to ${ROLE_LABELS[role]}`);
  },

  async setMemberStatus(actor: Actor, memberId: string, status: MemberStatus): Promise<void> {
    await delay();
    requirePermission(actor, "team:manage");
    const member = findManageableMember(actor, memberId);
    if (member.status === status) return;
    if (status === "active") requireSeat();
    db.members = db.members.map((m) => (m.id === memberId ? { ...m, status } : m));
    recordAudit(actor, "team", `${status === "active" ? "reactivated" : "deactivated"} ${member.name}`);
  },

  async removeMember(actor: Actor, memberId: string): Promise<void> {
    await delay();
    requirePermission(actor, "team:manage");
    const member = findManageableMember(actor, memberId);
    db.members = db.members.filter((m) => m.id !== memberId);
    db.conversations = db.conversations.map((c) => (c.assigneeId === memberId ? { ...c, assigneeId: null } : c));
    recordAudit(actor, "team", `removed ${member.name} from the organization`);
  },

  /** Public: what the invite link shows before the invitee signs in. Finds the invitation's business. */
  async getInvitation(invitationId: string): Promise<{ invitation: Invitation; orgId: string; orgName: string }> {
    await delay();
    const tenant = allTenants().find((t) => t.invitations.some((i) => i.id === invitationId));
    if (!tenant) throw new Error("This invitation link is invalid.");
    selectTenant(tenant.id);
    expireStaleInvitations();
    const invitation = db.invitations.find((i) => i.id === invitationId)!;
    return { invitation: structuredClone(invitation), orgId: tenant.id, orgName: db.business.name };
  },

  /**
   * Accepts a single-use invitation. Joins the inviting organization; never
   * creates a new one (plan §6.1). Someone who already works for another
   * business on Zenvora simply gains a second membership.
   */
  async acceptInvitation(invitationId: string, input: { name: string }): Promise<{ orgId: string; actor: Actor }> {
    await delay(400);
    const tenant = allTenants().find((t) => t.invitations.some((i) => i.id === invitationId));
    if (!tenant) throw new Error("This invitation link is invalid.");
    selectTenant(tenant.id);
    expireStaleInvitations();
    const invite = db.invitations.find((i) => i.id === invitationId)!;
    if (invite.status === "expired") throw new Error("This invitation has expired. Ask your admin to resend it.");
    if (invite.status === "revoked") throw new Error("This invitation was revoked.");
    if (invite.status === "accepted") throw new Error("This invitation has already been used.");
    if (db.members.some((m) => m.email === invite.email)) throw new Error("You're already a member of this organization. Log in instead.");

    const member: Member = {
      id: newId("m"),
      name: input.name.trim(),
      email: invite.email,
      role: invite.role,
      status: "active",
      joinedAt: now(),
      lastLoginAt: now(),
    };
    db.members = [...db.members, member];
    db.invitations = db.invitations.map((i) => (i.id === invitationId ? { ...i, status: "accepted" } : i));
    recordAudit(member.name, "team", `accepted the invitation and joined as ${ROLE_LABELS[member.role]}`);
    notify("invitation", "Invitation accepted", `${member.name} joined as ${ROLE_LABELS[member.role]}.`, "/app/team");
    saveNow();
    return { orgId: tenant.id, actor: { id: member.id, name: member.name, role: member.role } };
  },
};
