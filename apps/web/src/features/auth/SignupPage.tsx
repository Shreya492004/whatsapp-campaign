import { useState, type FormEvent } from "react";
import { Link, useNavigate } from "react-router";
import { Button } from "../../components/common/Button";
import { Checkbox, SelectField, TextField } from "../../components/common/Fields";
import { useSession } from "../../context/SessionContext";
import { errorMessage } from "../../hooks/useAction";
import { authService } from "../../services/authService";
import { isValidPhone } from "../../services/whatsappService";
import { isValidEmail } from "../../utils/format";
import { BROWSER_TIMEZONE } from "../../utils/time";
import { TIMEZONES } from "../settings/timezones";
import { AuthShell } from "./AuthShell";

export function SignupPage() {
  const { signInOrg } = useSession();
  const navigate = useNavigate();
  const [form, setForm] = useState({ businessName: "", ownerName: "", email: "", phone: "", password: "", timezone: BROWSER_TIMEZONE });
  const [agreed, setAgreed] = useState(false);
  const [touched, setTouched] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const set = (patch: Partial<typeof form>) => setForm({ ...form, ...patch });

  const errors = {
    businessName: form.businessName.trim() ? null : "Enter your business name.",
    ownerName: form.ownerName.trim() ? null : "Enter your name.",
    email: isValidEmail(form.email.trim()) ? null : "Enter a valid work email.",
    phone: isValidPhone(form.phone) ? null : "Include the country code, like +91 98765 43210.",
    password: form.password.length >= 10 ? null : "Use at least 10 characters.",
  };
  const show = (key: keyof typeof errors) => (touched ? errors[key] : null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setTouched(true);
    if (Object.values(errors).some(Boolean)) return;
    if (!agreed) return setError("Accept the Terms and Privacy Policy to continue.");
    setBusy(true);
    setError(null);
    try {
      const { orgId, actor } = await authService.register(form);
      signInOrg(orgId, actor);
      navigate("/app");
    } catch (err) {
      setError(errorMessage(err));
      setBusy(false);
    }
  }

  return (
    <AuthShell
      title="Create your workspace"
      subtitle="For any business that talks to customers on WhatsApp. You'll get your own private workspace and be its Owner."
      footer={
        <>
          Already have an account? <Link to="/login">Log in</Link>. Invited by a teammate? Use the link in your invitation email.
        </>
      }
    >
      <form className="form" onSubmit={submit} noValidate>
        <TextField label="Business name" autoComplete="organization" value={form.businessName} error={show("businessName")} onChange={(e) => set({ businessName: e.target.value })} autoFocus />
        <TextField label="Your name" autoComplete="name" value={form.ownerName} error={show("ownerName")} onChange={(e) => set({ ownerName: e.target.value })} />
        <TextField label="Work email" type="email" autoComplete="email" value={form.email} error={show("email")} onChange={(e) => set({ email: e.target.value })} />
        <TextField label="Business phone" type="tel" autoComplete="tel" placeholder="+91 98765 43210" value={form.phone} error={show("phone")} onChange={(e) => set({ phone: e.target.value })} />
        <SelectField label="Timezone" value={form.timezone} onChange={(e) => set({ timezone: e.target.value })} options={TIMEZONES.map((t) => ({ value: t, label: t }))} hint="Used for business hours and scheduled campaigns." />
        <TextField label="Password" type="password" autoComplete="new-password" value={form.password} error={show("password")} hint="At least 10 characters." onChange={(e) => set({ password: e.target.value })} />
        <Checkbox
          checked={agreed}
          onChange={setAgreed}
          label={
            <>
              I agree to the <Link to="/terms">Terms</Link> and <Link to="/privacy">Privacy Policy</Link>
            </>
          }
        />
        {error && (
          <p className="alert alert-danger" role="alert">
            {error}
          </p>
        )}
        <Button type="submit" variant="primary" loading={busy} className="btn-block">
          Start free trial
        </Button>
        <p className="muted-note center">Demo build: your business is saved in this browser only.</p>
      </form>
    </AuthShell>
  );
}
