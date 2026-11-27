import { Link } from "react-router";
import { Icon } from "../../../components/icons/Icon";
import type { OnboardingStep } from "../../../services/dashboardService";

/** Getting-started steps for a new business; hidden once everything is done. */
export function OnboardingChecklist({ steps }: { steps: OnboardingStep[] }) {
  const done = steps.filter((s) => s.done).length;
  if (done === steps.length) return null;

  return (
    <section className="panel onboarding" aria-label="Getting started">
      <div className="panel-bar">
        <div>
          <h2 className="panel-title">Get your workspace ready</h2>
          <p className="muted-note">
            {done} of {steps.length} done
          </p>
        </div>
        <div className="meter onboarding-meter" role="progressbar" aria-valuemin={0} aria-valuemax={steps.length} aria-valuenow={done} aria-label="Setup progress">
          <span style={{ width: `${(done / steps.length) * 100}%` }} />
        </div>
      </div>
      <ol className="onboarding-steps">
        {steps.map((s) => (
          <li key={s.id} className={s.done ? "is-done" : undefined}>
            <span className="onboarding-check" aria-hidden="true">
              {s.done ? <Icon name="check" className="btn-icon" /> : null}
            </span>
            <span className="onboarding-copy">
              <span className="member-name">
                {s.title}
                {s.done && <span className="visually-hidden"> (done)</span>}
              </span>
              <span className="muted-note">{s.detail}</span>
            </span>
            {!s.done && (
              <Link className="btn btn-secondary btn-sm" to={s.link}>
                {s.action}
              </Link>
            )}
          </li>
        ))}
      </ol>
    </section>
  );
}
