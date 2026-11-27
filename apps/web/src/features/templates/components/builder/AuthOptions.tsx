import { Checkbox, TextField } from "../../../../components/common/Fields";
import type { AuthSettings } from "../../../../types/templates";

interface AuthOptionsProps {
  auth: AuthSettings;
  onChange: (auth: AuthSettings) => void;
}

/** Authentication templates have fixed wording; only these options change. */
export function AuthOptions({ auth, onChange }: AuthOptionsProps) {
  const set = (patch: Partial<AuthSettings>) => onChange({ ...auth, ...patch });

  return (
    <>
      <section className="builder-section">
        <h3 className="builder-section-title">Code delivery setup</h3>
        <p className="muted-note">Choose how customers send the code from WhatsApp to your app or website.</p>
        <div className="choice-list">
          <label className="role-option">
            <input type="radio" name="delivery" checked={auth.delivery === "copy_code"} onChange={() => set({ delivery: "copy_code" })} />
            <span>
              <span className="role-option-title">Copy code</span>
              <span className="role-option-description">Basic authentication. The customer taps a button to copy the code and pastes it into your app or site.</span>
            </span>
          </label>
          <label className="role-option">
            <input type="radio" name="delivery" checked={auth.delivery === "one_tap"} onChange={() => set({ delivery: "one_tap" })} />
            <span>
              <span className="role-option-title">One-tap autofill</span>
              <span className="role-option-description">Recommended for Android apps. The code is filled in automatically; it falls back to Copy code on other devices.</span>
            </span>
          </label>
        </div>
        {auth.delivery === "one_tap" && (
          <div className="form-grid">
            <TextField label="Android package name" placeholder="com.example.app" value={auth.packageName} onChange={(e) => set({ packageName: e.target.value.trim() })} />
            <TextField label="App signature hash" placeholder="11 characters" maxLength={11} value={auth.signatureHash} onChange={(e) => set({ signatureHash: e.target.value.trim() })} />
          </div>
        )}
      </section>

      <section className="builder-section">
        <h3 className="builder-section-title">Content</h3>
        <p className="muted-note">The message text is fixed for authentication templates. You can add these notes.</p>
        <Checkbox
          checked={auth.addSecurityRecommendation}
          onChange={(v) => set({ addSecurityRecommendation: v })}
          label="Add security recommendation"
          description='Adds "For your security, do not share this code." to the message.'
        />
        <Checkbox
          checked={auth.expiryMinutes !== null}
          onChange={(v) => set({ expiryMinutes: v ? 10 : null })}
          label="Add expiry time for the code"
          description="Shows how long the code is valid in the footer."
        />
        {auth.expiryMinutes !== null && (
          <div className="expiry-row">
            <TextField
              label="Expires in (minutes)"
              type="number"
              min={1}
              max={90}
              value={auth.expiryMinutes}
              hint="Between 1 and 90 minutes."
              onChange={(e) => set({ expiryMinutes: Math.round(Number(e.target.value)) || 1 })}
            />
          </div>
        )}
      </section>
    </>
  );
}
