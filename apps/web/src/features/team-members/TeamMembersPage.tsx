import { useMemo, useState } from "react";
import { Button } from "../../components/common/Button";
import { ConfirmDialog, type ConfirmRequest } from "../../components/common/ConfirmDialog";
import { EmptyState } from "../../components/common/EmptyState";
import { PageHeader } from "../../components/common/PageHeader";
import { Tabs, type TabItem } from "../../components/common/Tabs";
import { useToast } from "../../components/common/Toast";
import { assignableRoles, hasPermission } from "../../config/permissions";
import { ROLE_LABELS } from "../../types/roles";
import type { Actor, Invitation, Member } from "../../types/team";
import { ActivityLog } from "../../components/common/ActivityLog";
import { ChangeRoleModal } from "./components/ChangeRoleModal";
import { InvitationsTable } from "./components/InvitationsTable";
import { InviteMemberModal } from "./components/InviteMemberModal";
import { MemberFilters, type MemberFilterValues } from "./components/MemberFilters";
import { MembersTable } from "./components/MembersTable";
import { RoleGuide } from "./components/RoleGuide";
import { TeamSummary } from "./components/TeamSummary";
import { useTeamMembers } from "./useTeamMembers";
import "./team-members.css";

type TabId = "members" | "invitations" | "activity" | "roles";

interface TeamMembersPageProps {
  actor: Actor;
}

export function TeamMembersPage({ actor }: TeamMembersPageProps) {
  const team = useTeamMembers(actor);
  const toast = useToast();
  const [tab, setTab] = useState<TabId>("members");
  const [filters, setFilters] = useState<MemberFilterValues>({ query: "", role: "all", status: "all" });
  const [inviteOpen, setInviteOpen] = useState(false);
  const [roleTarget, setRoleTarget] = useState<Member | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);

  const roles = assignableRoles(actor.role);
  const canInvite = hasPermission(actor.role, "team:invite") && roles.length > 0;
  const data = team.data;

  const filteredMembers = useMemo(() => {
    if (!data) return [];
    const query = filters.query.trim().toLowerCase();
    return data.members.filter(
      (m) =>
        (filters.role === "all" || m.role === filters.role) &&
        (filters.status === "all" || m.status === filters.status) &&
        (!query || m.name.toLowerCase().includes(query) || m.email.includes(query)),
    );
  }, [data, filters]);

  if (!hasPermission(actor.role, "team:view")) {
    return (
      <EmptyState
        icon="lock"
        title="Team Members is restricted"
        message={`The ${ROLE_LABELS[actor.role]} role can't manage team members. Ask your organization's owner or admin.`}
      />
    );
  }

  /** Runs an action and reports the outcome as a toast. */
  async function withToast(action: () => Promise<void>, success: string) {
    try {
      await action();
      toast(success);
    } catch (err) {
      toast(err instanceof Error ? err.message : "Something went wrong.", "error");
    }
  }

  function askToggleStatus(member: Member) {
    const deactivate = member.status === "active";
    setConfirm({
      title: deactivate ? `Deactivate ${member.name}?` : `Reactivate ${member.name}?`,
      message: deactivate
        ? "They lose access right away and their seat is released. Their history is kept and you can reactivate them later."
        : "They regain access with their current role. This uses one seat.",
      confirmLabel: deactivate ? "Deactivate" : "Reactivate",
      destructive: deactivate,
      onConfirm: () =>
        withToast(
          () => team.setMemberStatus(member.id, deactivate ? "deactivated" : "active"),
          `${member.name} ${deactivate ? "deactivated" : "reactivated"}.`,
        ),
    });
  }

  function askRemove(member: Member) {
    setConfirm({
      title: `Remove ${member.name}?`,
      message:
        "This removes their membership in this organization. Their Zenvora account and other organizations are not affected.",
      confirmLabel: "Remove member",
      destructive: true,
      onConfirm: () => withToast(() => team.removeMember(member.id), `${member.name} removed.`),
    });
  }

  function askRevoke(invite: Invitation) {
    setConfirm({
      title: "Revoke invitation?",
      message: `The link sent to ${invite.email} stops working immediately and the seat is released.`,
      confirmLabel: "Revoke",
      destructive: true,
      onConfirm: () => withToast(() => team.revokeInvitation(invite.id), "Invitation revoked."),
    });
  }

  const tabs: TabItem<TabId>[] = [
    { id: "members", label: "Members", count: data?.members.length },
    {
      id: "invitations",
      label: "Invitations",
      count: data?.invitations.filter((i) => i.status === "pending").length,
    },
    { id: "activity", label: "Activity" },
    { id: "roles", label: "Roles" },
  ];

  return (
    <div className="team-page">
      <PageHeader
        breadcrumbs={["Workspace", "Team Members"]}
        title="Team Members"
        description="Invite employees and control what each person can access. Every member signs in with their own account."
        actions={
          canInvite && (
            <Button variant="primary" icon="plus" onClick={() => setInviteOpen(true)} disabled={!data}>
              Invite member
            </Button>
          )
        }
      />

      {team.loading && !data && <p className="loading">Loading team…</p>}

      {team.error && (
        <div className="alert alert-danger" role="alert">
          {team.error}{" "}
          <Button size="sm" variant="ghost" onClick={() => void team.reload()}>
            Try again
          </Button>
        </div>
      )}

      {data && (
        <>
          <TeamSummary data={data} />

          <Tabs label="Team sections" tabs={tabs} active={tab} onChange={setTab} />

          <section className="tab-panel" id={`panel-${tab}`} role="tabpanel" aria-labelledby={`tab-${tab}`}>
            {tab === "members" && (
              <>
                <MemberFilters value={filters} onChange={setFilters} />
                <MembersTable
                  actor={actor}
                  members={filteredMembers}
                  onChangeRole={setRoleTarget}
                  onToggleStatus={askToggleStatus}
                  onRemove={askRemove}
                />
              </>
            )}
            {tab === "invitations" && (
              <InvitationsTable
                actor={actor}
                invitations={data.invitations}
                onResend={(invite) =>
                  void withToast(() => team.resendInvitation(invite.id), `Invitation resent to ${invite.email}.`)
                }
                onRevoke={askRevoke}
              />
            )}
            {tab === "activity" && <ActivityLog entries={data.audit} emptyMessage="Invitations and role changes appear here." />}
            {tab === "roles" && <RoleGuide />}
          </section>

          <InviteMemberModal
            open={inviteOpen}
            roles={roles}
            data={data}
            onClose={() => setInviteOpen(false)}
            onInvite={async (email, role) => {
              await team.invite(email, role);
              toast(`Invitation sent to ${email}.`);
              setTab("invitations");
            }}
          />

          <ChangeRoleModal
            member={roleTarget}
            roles={roles}
            onClose={() => setRoleTarget(null)}
            onSave={async (member, role) => {
              await team.changeRole(member.id, role);
              toast(`${member.name} is now ${ROLE_LABELS[role]}.`);
            }}
          />
        </>
      )}

      <ConfirmDialog request={confirm} onClose={() => setConfirm(null)} />
    </div>
  );
}
