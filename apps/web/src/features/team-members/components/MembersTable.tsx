import { Avatar } from "../../../components/common/Avatar";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { EmptyState } from "../../../components/common/EmptyState";
import { canManageMember, manageBlockedReason } from "../../../config/permissions";
import type { Actor, Member } from "../../../types/team";
import { formatDate, formatRelative } from "../../../utils/format";
import { MemberStatusBadge, RoleBadge } from "./TeamBadges";

interface MembersTableProps {
  actor: Actor;
  members: Member[];
  onChangeRole: (member: Member) => void;
  onToggleStatus: (member: Member) => void;
  onRemove: (member: Member) => void;
}

export function MembersTable({ actor, members, onChangeRole, onToggleStatus, onRemove }: MembersTableProps) {
  if (members.length === 0) {
    return (
      <EmptyState
        icon="users"
        title="No members match"
        message="Try a different search or clear the filters."
      />
    );
  }

  return (
    <div className="table-wrap">
      <table className="data-table">
        <thead>
          <tr>
            <th scope="col">Member</th>
            <th scope="col">Role</th>
            <th scope="col">Status</th>
            <th scope="col">Joined</th>
            <th scope="col">Last login</th>
            <th scope="col" className="col-actions">
              <span className="visually-hidden">Actions</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {members.map((member) => {
            const manageable = canManageMember(actor, member);
            const inactive = member.status === "deactivated";
            return (
              <tr key={member.id} className={inactive ? "row-muted" : undefined}>
                <td>
                  <div className="member-cell">
                    <Avatar name={member.name} muted={inactive} />
                    <div className="member-copy">
                      <div className="member-name">
                        {member.name}
                        {member.id === actor.id && <Badge tone="brand">You</Badge>}
                      </div>
                      <div className="member-email">{member.email}</div>
                    </div>
                  </div>
                </td>
                <td>
                  <RoleBadge role={member.role} />
                </td>
                <td>
                  <MemberStatusBadge status={member.status} />
                </td>
                <td>{formatDate(member.joinedAt)}</td>
                <td>{member.lastLoginAt ? formatRelative(member.lastLoginAt) : "Never"}</td>
                <td className="col-actions">
                  {manageable ? (
                    <div className="row-actions">
                      <Button size="sm" variant="ghost" onClick={() => onChangeRole(member)}>
                        Change role
                      </Button>
                      <Button size="sm" variant="ghost" onClick={() => onToggleStatus(member)}>
                        {inactive ? "Reactivate" : "Deactivate"}
                      </Button>
                      <Button size="sm" variant="ghost" className="btn-text-danger" onClick={() => onRemove(member)}>
                        Remove
                      </Button>
                    </div>
                  ) : (
                    <span className="muted-note">{manageBlockedReason(actor, member)}</span>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
