import type { Role } from "../types/roles";
import type { Actor, Invitation, Member, MemberStatus, TeamSnapshot } from "../types/team";
import { api, setAccessToken } from "./apiClient";
import { workspace } from "./workspace";

/**
 * /api/v1 team endpoints (/team, /members, /invitations). The server runs the
 * role permission, seat quota and resource-state checks.
 */

export const INVITATION_TTL_DAYS = 7;

/** The API sends `seatLimit: null` for Custom; the pages expect Infinity. */
type TeamSnapshotWire = Omit<TeamSnapshot, "seatLimit"> & { seatLimit: number | null };

export const teamService = {
  async list(_actor: Actor): Promise<TeamSnapshot> {
    const snapshot = await api.get<TeamSnapshotWire>("/team");
    return { ...snapshot, seatLimit: snapshot.seatLimit ?? Infinity };
  },

  /** Active members for synchronous pickers, from the workspace summary. */
  listActiveMembers(): Member[] {
    return workspace()
      .members.filter((m) => m.status === "active")
      .map((m) => ({ id: m.id, name: m.name, email: "", role: m.role, status: m.status, joinedAt: "", lastLoginAt: null }));
  },

  async activeMembers(): Promise<Member[]> {
    return api.get<Member[]>("/members/active");
  },

  async invite(_actor: Actor, input: { email: string; role: Role }): Promise<void> {
    await api.post("/invitations", input);
  },

  async resendInvitation(_actor: Actor, invitationId: string): Promise<void> {
    await api.post(`/invitations/${encodeURIComponent(invitationId)}/resend`);
  },

  async revokeInvitation(_actor: Actor, invitationId: string): Promise<void> {
    await api.post(`/invitations/${encodeURIComponent(invitationId)}/revoke`);
  },

  async changeRole(_actor: Actor, memberId: string, role: Role): Promise<void> {
    await api.patch(`/members/${encodeURIComponent(memberId)}/role`, { role });
  },

  async setMemberStatus(_actor: Actor, memberId: string, status: MemberStatus): Promise<void> {
    await api.patch(`/members/${encodeURIComponent(memberId)}/status`, { status });
  },

  async removeMember(_actor: Actor, memberId: string): Promise<void> {
    await api.delete(`/members/${encodeURIComponent(memberId)}`);
  },

  /** Public: what the invite link shows before the invitee signs in. */
  async getInvitation(invitationId: string): Promise<{ invitation: Invitation; orgId: string; orgName: string }> {
    return api.get(`/public/invitations/${encodeURIComponent(invitationId)}`, { org: false, retryOn401: false });
  },

  /**
   * Accepts a single-use invitation. Joins the inviting organization; never
   * creates a new one (plan §6.1). Someone who already has a Zenvora account
   * enters that account's password and gains a second membership.
   */
  async acceptInvitation(invitationId: string, input: { name: string; password: string }): Promise<{ orgId: string; actor: Actor }> {
    const res = await api.post<{ accessToken: string; orgId: string; actor: Actor }>(
      `/public/invitations/${encodeURIComponent(invitationId)}/accept`,
      input,
      { org: false, retryOn401: false },
    );
    setAccessToken(res.accessToken);
    return { orgId: res.orgId, actor: res.actor };
  },
};
