import { useState, type FormEvent } from "react";
import { Link, useNavigate, useParams } from "react-router";
import { Button } from "../../components/common/Button";
import { TextField } from "../../components/common/Fields";
import { ResourceView } from "../../components/common/ResourceView";
import { useSession } from "../../context/SessionContext";
import { errorMessage } from "../../hooks/useAction";
import { useResource } from "../../hooks/useResource";
import { teamService } from "../../services/teamService";
import { ROLE_DESCRIPTIONS, ROLE_LABELS } from "../../types/roles";
import { AuthShell } from "./AuthShell";

/**
 * Invitation acceptance (plan §6.1). New users create an account; the
 * membership joins the inviter's existing organization. It never creates a
 * new organization.
 */
export function InviteAcceptPage() {
  const { invitationId = "" } = useParams();
  const resource = useResource(() => teamService.getInvitation(invitationId), [invitationId]);
  const { signInOrg } = useSession();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function accept(e: FormEvent) {
    e.preventDefault();
    if (!name.trim()) return setError("Enter your name.");
    if (password.length < 10) return setError("Use a password of at least 10 characters.");
    setBusy(true);
    setError(null);
    try {
      const { orgId, actor } = await teamService.acceptInvitation(invitationId, { name, password });
      signInOrg(orgId, actor);
      navigate("/app");
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  }

  return (
    <ResourceView resource={resource} loadingLabel="Checking your invitation…">
      {({ invitation, orgName }) => {
        const usable = invitation.status === "pending";
        return (
          <AuthShell
            title={usable ? `Join ${orgName}` : "This invitation can't be used"}
            subtitle={
              usable ? (
                <>
                  You've been invited as <strong>{ROLE_LABELS[invitation.role]}</strong> by {invitation.invitedBy}. {ROLE_DESCRIPTIONS[invitation.role]}
                </>
              ) : invitation.status === "expired" ? (
                "It has expired. Ask your admin to resend it."
              ) : invitation.status === "revoked" ? (
                "It was revoked by an admin."
              ) : (
                "It has already been accepted. Log in instead."
              )
            }
            footer={
              <>
                Already have a Zenvora account? <Link to="/login">Log in</Link> with {invitation.email} to accept.
              </>
            }
          >
            {usable ? (
              <form className="form" onSubmit={accept} noValidate>
                <TextField label="Email" value={invitation.email} disabled hint="Invitations are tied to this email." />
                <TextField label="Your name" autoComplete="name" value={name} onChange={(e) => setName(e.target.value)} autoFocus />
                <TextField label="Create a password" type="password" autoComplete="new-password" value={password} onChange={(e) => setPassword(e.target.value)} hint="At least 10 characters." />
                {error && (
                  <p className="alert alert-danger" role="alert">
                    {error}
                  </p>
                )}
                <Button type="submit" variant="primary" loading={busy} className="btn-block">
                  Accept and join
                </Button>
              </form>
            ) : (
              <Link className="btn btn-primary btn-md btn-block" to="/login">
                Go to login
              </Link>
            )}
          </AuthShell>
        );
      }}
    </ResourceView>
  );
}
