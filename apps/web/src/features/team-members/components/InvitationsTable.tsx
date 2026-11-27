import { Link } from "react-router";
import { Button } from "../../../components/common/Button";
import { EmptyState } from "../../../components/common/EmptyState";
import { assignableRoles } from "../../../config/permissions";
import type { Actor, Invitation } from "../../../types/team";
import { formatDate, formatRelative } from "../../../utils/format";
import { InvitationStatusBadge, RoleBadge } from "./TeamBadges";

interface InvitationsTableProps {
  actor: Actor;
  invitations: Invitation[];
  onResend: (invitation: Invitation) => void;
  onRevoke: (invitation: Invitation) => void;
}

export function InvitationsTable({ actor, invitations, onResend, onRevoke }: InvitationsTableProps) {
  if (invitations.length === 0) {
    return (
      <EmptyState
        icon="mail"
        title="No invitations yet"
        message="Invite a teammate by email. They join this organization with their own login."
      />
    );
  }

  const allowedRoles = assignableRoles(actor.role);

  return (
    <div className="table-wrap">
      <table className="data-table">
        <thead>
          <tr>
            <th scope="col">Email</th>
            <th scope="col">Role</th>
            <th scope="col">Status</th>
            <th scope="col">Invited by</th>
            <th scope="col">Sent</th>
            <th scope="col">Expires</th>
            <th scope="col" className="col-actions">
              <span className="visually-hidden">Actions</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {invitations.map((invite) => {
            const manageable = allowedRoles.includes(invite.role);
            return (
              <tr key={invite.id} className={invite.status === "revoked" || invite.status === "accepted" ? "row-muted" : undefined}>
                <td className="member-name">{invite.email}</td>
                <td>
                  <RoleBadge role={invite.role} />
                </td>
                <td>
                  <InvitationStatusBadge status={invite.status} />
                </td>
                <td>{invite.invitedBy}</td>
                <td>{formatDate(invite.sentAt)}</td>
                <td>{invite.status === "revoked" || invite.status === "accepted" ? "—" : formatRelative(invite.expiresAt)}</td>
                <td className="col-actions">
                  {!manageable ? (
                    <span className="muted-note">Only the owner manages this</span>
                  ) : invite.status === "revoked" || invite.status === "accepted" ? null : (
                    <div className="row-actions">
                      {invite.status === "pending" && (
                        <Link
                          className="btn btn-ghost btn-sm"
                          to={`/invite/${invite.id}`}
                          title="Demo: opens the link the invitee receives by email"
                        >
                          Open invite link
                        </Link>
                      )}
                      <Button size="sm" variant="ghost" onClick={() => onResend(invite)}>
                        Resend
                      </Button>
                      {invite.status === "pending" && (
                        <Button size="sm" variant="ghost" className="btn-text-danger" onClick={() => onRevoke(invite)}>
                          Revoke
                        </Button>
                      )}
                    </div>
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
