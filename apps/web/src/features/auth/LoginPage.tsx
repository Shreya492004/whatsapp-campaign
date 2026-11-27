import { useState, type FormEvent } from "react";
import { Link, Navigate, useLocation, useNavigate } from "react-router";
import { Button } from "../../components/common/Button";
import { TextField } from "../../components/common/Fields";
import { useSession } from "../../context/SessionContext";
import { errorMessage } from "../../hooks/useAction";
import { STAFF_DEMO_EMAIL, authService, demoEmails, type Membership } from "../../services/authService";
import { resetDemoData } from "../../services/persistence";
import { ROLE_LABELS } from "../../types/roles";
import { AuthShell } from "./AuthShell";

export function LoginPage() {
  const { session, signInOrg, signInStaff } = useSession();
  const navigate = useNavigate();
  const location = useLocation();
  const from = (location.state as { from?: string } | null)?.from;
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [choices, setChoices] = useState<Membership[] | null>(null);

  if (session) return <Navigate to={session.kind === "staff" ? "/super" : "/app"} replace />;

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const result = await authService.login(email, password);
      if (result.kind === "staff") {
        signInStaff(result.name);
        navigate("/super");
      } else if (result.kind === "choose") {
        setChoices(result.memberships);
        setBusy(false);
      } else {
        signInOrg(result.orgId, result.actor);
        navigate(from?.startsWith("/app") ? from : "/app");
      }
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  }

  function choose(m: Membership) {
    authService.chooseOrg(m);
    signInOrg(m.orgId, m.actor);
    navigate("/app");
  }

  if (choices) {
    return (
      <AuthShell title="Choose a workspace" subtitle="Your account belongs to more than one business. You can switch later from the sidebar.">
        <ul className="item-list org-choices">
          {choices.map((m) => (
            <li key={m.orgId}>
              <button type="button" className="org-choice" onClick={() => choose(m)}>
                <span className="member-name">{m.orgName}</span>
                <span className="member-email">{ROLE_LABELS[m.actor.role]}</span>
              </button>
            </li>
          ))}
        </ul>
        <Button variant="ghost" className="btn-block" onClick={() => setChoices(null)}>
          Use a different account
        </Button>
      </AuthShell>
    );
  }

  return (
    <AuthShell
      title="Log in"
      subtitle="Welcome back. Each team member uses their own account."
      footer={
        <>
          New to Zenvora? <Link to="/signup">Create a workspace</Link>
        </>
      }
    >
      <form className="form" onSubmit={submit} noValidate>
        <TextField label="Work email" type="email" autoComplete="username" value={email} onChange={(e) => setEmail(e.target.value)} autoFocus />
        <TextField label="Password" type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} />
        {error && (
          <p className="alert alert-danger" role="alert">
            {error}
          </p>
        )}
        <Button type="submit" variant="primary" loading={busy} className="btn-block">
          Log in
        </Button>
        <p className="muted-note center">Forgot your password? Ask your organization's admin, or contact support.</p>
      </form>

      <details className="demo-accounts">
        <summary>Demo accounts</summary>
        <p className="muted-note">
          This build has no real authentication. These accounts belong to the sample business "Demo Company". Pick one to fill in its email, then enter any
          password. Businesses you create with Sign up are saved in this browser; log in with the email you used.
        </p>
        <ul className="item-list">
          {demoEmails().map((d) => (
            <li key={d.role}>
              <button type="button" className="link-button" onClick={() => setEmail(d.email)}>
                <span className="member-name">{d.name}</span>
                <span className="member-email">
                  {ROLE_LABELS[d.role]} · {d.email}
                  {!d.active && " · deactivated"}
                </span>
              </button>
            </li>
          ))}
          <li>
            <button type="button" className="link-button" onClick={() => setEmail(STAFF_DEMO_EMAIL)}>
              <span className="member-name">Zenvora staff</span>
              <span className="member-email">Super Admin · {STAFF_DEMO_EMAIL}</span>
            </button>
          </li>
        </ul>
        <Button size="sm" variant="ghost" className="btn-text-danger" onClick={resetDemoData}>
          Reset demo data
        </Button>
        <p className="muted-note">Deletes every business created in this browser and restores the sample data.</p>
      </details>
    </AuthShell>
  );
}
