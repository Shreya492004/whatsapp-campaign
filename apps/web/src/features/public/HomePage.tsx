import { Link } from "react-router";
import { Icon } from "../../components/icons/Icon";
import { TemplatePreview } from "../templates/components/TemplatePreview";
import { FEATURES } from "./content";

export function HomePage() {
  return (
    <>
      <section className="hero">
        <div className="site-container hero-grid">
          <div>
            <p className="kicker">Official WhatsApp Business Platform</p>
            <h1 className="hero-title">Talk to every customer on WhatsApp, as one team.</h1>
            <p className="hero-lead">
              Zenvora brings contacts, approved templates, campaigns, a shared inbox and automation together, with consent and Meta's rules built in.
            </p>
            <div className="hero-actions">
              <Link className="btn btn-primary btn-lg" to="/signup">
                Start free trial
              </Link>
              <Link className="btn btn-secondary btn-lg" to="/contact">
                Contact sales
              </Link>
            </div>
            <p className="muted-note">Free trial available. Meta messaging charges are billed separately by Meta.</p>
          </div>
          <div className="hero-visual" aria-hidden="true">
            <TemplatePreview
              businessName="Your Business"
              header="Order confirmed"
              body={"Hi Alex,\nYour order REF-1042 is confirmed. We'll message you here when it's on the way."}
              footer="Your Business"
              buttons={[{ type: "quick_reply", text: "Track order", value: "" }]}
            />
          </div>
        </div>
      </section>

      <section className="site-section">
        <div className="site-container">
          <h2 className="section-title">Everything your team needs for WhatsApp</h2>
          <div className="feature-grid">
            {FEATURES.slice(0, 6).map((f) => (
              <article key={f.title} className="feature-card">
                <span className="feature-icon" aria-hidden="true">
                  <Icon name={f.icon} />
                </span>
                <h3>{f.title}</h3>
                <p>{f.body}</p>
              </article>
            ))}
          </div>
          <p className="center">
            <Link to="/features">See all features</Link>
          </p>
        </div>
      </section>

      <section className="site-section site-section-alt">
        <div className="site-container">
          <h2 className="section-title">How it works</h2>
          <ol className="steps">
            <li>
              <strong>Create your workspace</strong>
              <span>Sign up with your business details. You're the Owner.</span>
            </li>
            <li>
              <strong>Connect WhatsApp</strong>
              <span>Authorize your WhatsApp Business Account on Meta's own sign-up window.</span>
            </li>
            <li>
              <strong>Import contacts and invite your team</strong>
              <span>Bring opted-in contacts by CSV and give each teammate their own login.</span>
            </li>
            <li>
              <strong>Send, reply and automate</strong>
              <span>Get templates approved, run campaigns and handle replies together.</span>
            </li>
          </ol>
        </div>
      </section>

      <section className="site-section">
        <div className="site-container cta-band">
          <div>
            <h2>Ready to bring your WhatsApp conversations together?</h2>
            <p>Start a free trial or talk to us about your team's needs.</p>
          </div>
          <div className="hero-actions">
            <Link className="btn btn-primary btn-lg" to="/signup">
              Get started
            </Link>
            <Link className="btn btn-secondary btn-lg" to="/pricing">
              See pricing
            </Link>
          </div>
        </div>
      </section>
    </>
  );
}
