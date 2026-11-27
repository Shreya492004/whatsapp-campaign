import { useState, type FormEvent } from "react";
import { Link } from "react-router";
import { Button } from "../../components/common/Button";
import { TextAreaField, TextField } from "../../components/common/Fields";
import { Icon } from "../../components/icons/Icon";
import { PRICES_ARE_DRAFT } from "../../config/plans";
import { delay } from "../../services/serviceUtils";
import { platform } from "../../services/store";
import type { BillingCycle } from "../../types/billing";
import { isValidEmail } from "../../utils/format";
import { CycleToggle, PlanComparison, PlanPrice } from "../billing/components/PlanComparison";
import { FAQS, FEATURES, USE_CASES } from "./content";

function PageIntro({ kicker, title, lead }: { kicker: string; title: string; lead: string }) {
  return (
    <section className="page-intro">
      <div className="site-container">
        <p className="kicker">{kicker}</p>
        <h1 className="hero-title">{title}</h1>
        <p className="hero-lead">{lead}</p>
      </div>
    </section>
  );
}

export function FeaturesPage() {
  return (
    <>
      <PageIntro kicker="Features" title="Built for WhatsApp, the right way" lead="Every module follows Meta's policies on templates, consent and the 24-hour window, so your number stays healthy." />
      <section className="site-section">
        <div className="site-container feature-list">
          {FEATURES.map((f) => (
            <article key={f.title} className="feature-row">
              <span className="feature-icon" aria-hidden="true">
                <Icon name={f.icon} />
              </span>
              <div>
                <h2>{f.title}</h2>
                <p>{f.body}</p>
                <ul>
                  {f.points.map((p) => (
                    <li key={p}>{p}</li>
                  ))}
                </ul>
              </div>
            </article>
          ))}
        </div>
      </section>
    </>
  );
}

export function UseCasesPage() {
  return (
    <>
      <PageIntro kicker="Use cases" title="Made for businesses that talk to customers every day" lead="A few ways teams use Zenvora. Every message goes only to people who opted in." />
      <section className="site-section">
        <div className="site-container feature-grid">
          {USE_CASES.map((u) => (
            <article key={u.title} className="feature-card">
              <h2>{u.title}</h2>
              <p>{u.body}</p>
              <ul>
                {u.examples.map((e) => (
                  <li key={e}>{e}</li>
                ))}
              </ul>
            </article>
          ))}
        </div>
      </section>
    </>
  );
}

export function PricingPage() {
  const [cycle, setCycle] = useState<BillingCycle>("monthly");
  const plans = platform.plans.filter((p) => !p.archived).sort((a, b) => a.displayOrder - b.displayOrder);
  return (
    <>
      <PageIntro kicker="Pricing" title="One platform, every plan" lead="All plans use the same workspace. Higher plans raise limits and unlock scheduling, advanced analytics and API access." />
      <section className="site-section">
        <div className="site-container stack-lg">
          <div className="center">
            <CycleToggle cycle={cycle} onChange={setCycle} />
          </div>
          <div className="price-cards">
            {plans.map((p) => (
              <article key={p.id} className={`price-card${p.id === "growth" ? " is-featured" : ""}`}>
                {p.id === "growth" && <span className="price-flag">Most popular</span>}
                <h2>{p.name}</h2>
                <p className="muted-note">{p.tagline}</p>
                <PlanPrice plan={p} cycle={cycle} />
                <Link className={`btn ${p.id === "growth" ? "btn-primary" : "btn-secondary"} btn-md`} to={p.price ? "/signup" : "/contact"}>
                  {p.price ? "Start free trial" : "Contact sales"}
                </Link>
              </article>
            ))}
          </div>
          <PlanComparison plans={plans} cycle={cycle} renderAction={() => null} />
          <div className="guide-note">
            <p>
              <strong>Meta charges are separate.</strong> Your Zenvora plan covers the platform. WhatsApp messages are charged by Meta to your WhatsApp Business Account. *Unlimited stored contacts are subject to fair use and don't mean unlimited messages.
              {PRICES_ARE_DRAFT && " Prices shown are drafts and may change before launch."}
            </p>
          </div>
        </div>
      </section>
    </>
  );
}

export function AboutPage() {
  return (
    <>
      <PageIntro kicker="About" title="Customer messaging people actually want" lead="Zenvora helps businesses reach customers on WhatsApp without spam, shared passwords or guesswork." />
      <section className="site-section">
        <div className="site-container prose">
          <h2>What we believe</h2>
          <p>Messaging works when customers asked for it. That's why consent, opt-outs and Meta's template rules are part of the product, not an afterthought.</p>
          <h2>How we build</h2>
          <ul>
            <li>Every business owns its WhatsApp account and data. Each organization's data is strictly separated.</li>
            <li>Every employee has their own login, with a role that matches their job.</li>
            <li>We never ask for your Meta password. You authorize access on Meta's own window.</li>
            <li>We're clear about costs: our subscription and Meta's message charges are separate.</li>
          </ul>
        </div>
      </section>
    </>
  );
}

export function FaqPage() {
  return (
    <>
      <PageIntro kicker="FAQs" title="Questions, answered" lead="Can't find what you need? Contact us and we'll help." />
      <section className="site-section">
        <div className="site-container faq-list">
          {FAQS.map((f) => (
            <details key={f.q} className="faq">
              <summary>{f.q}</summary>
              <p>{f.a}</p>
            </details>
          ))}
        </div>
      </section>
    </>
  );
}

export function ContactPage() {
  const [form, setForm] = useState({ name: "", email: "", company: "", message: "" });
  const [sent, setSent] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!form.name.trim() || !isValidEmail(form.email.trim()) || !form.message.trim()) {
      return setError("Add your name, a valid work email and a message.");
    }
    setBusy(true);
    setError(null);
    await delay(500); // Production: POST to the sales inbox / CRM.
    setBusy(false);
    setSent(true);
  }

  return (
    <>
      <PageIntro kicker="Contact" title="Talk to our team" lead="Questions about plans, Enterprise limits or getting started? We usually reply within one business day." />
      <section className="site-section">
        <div className="site-container contact-grid">
          {sent ? (
            <div className="panel stack" role="status">
              <h2 className="panel-title">Thanks, {form.name.split(" ")[0]}!</h2>
              <p>We've received your message and will reply to {form.email}.</p>
            </div>
          ) : (
            <form className="panel form" onSubmit={submit} noValidate>
              <div className="form-grid">
                <TextField label="Your name" value={form.name} onChange={(e) => setForm({ ...form, name: e.target.value })} autoComplete="name" />
                <TextField label="Work email" type="email" value={form.email} onChange={(e) => setForm({ ...form, email: e.target.value })} autoComplete="email" />
                <TextField label="Company" value={form.company} onChange={(e) => setForm({ ...form, company: e.target.value })} autoComplete="organization" />
              </div>
              <TextAreaField label="How can we help?" rows={5} value={form.message} onChange={(e) => setForm({ ...form, message: e.target.value })} />
              {error && (
                <p className="alert alert-danger" role="alert">
                  {error}
                </p>
              )}
              <div className="form-actions">
                <Button type="submit" variant="primary" loading={busy}>
                  Send message
                </Button>
              </div>
            </form>
          )}
          <aside className="stack">
            <div className="feature-card">
              <h2>Sales</h2>
              <p>Enterprise plans, custom limits and onboarding help.</p>
            </div>
            <div className="feature-card">
              <h2>Support</h2>
              <p>Existing customers can reach support from inside their workspace.</p>
            </div>
          </aside>
        </div>
      </section>
    </>
  );
}

function LegalPage({ title, sections }: { title: string; sections: [string, string][] }) {
  return (
    <>
      <PageIntro kicker="Legal" title={title} lead="Draft structure. Final wording must be reviewed by legal counsel before launch." />
      <section className="site-section">
        <div className="site-container prose">
          {sections.map(([h, p]) => (
            <section key={h}>
              <h2>{h}</h2>
              <p>{p}</p>
            </section>
          ))}
        </div>
      </section>
    </>
  );
}

export function PrivacyPage() {
  return (
    <LegalPage
      title="Privacy Policy"
      sections={[
        ["What we collect", "Account details for your team, your organization's business profile, and the customer data you choose to store in Zenvora, such as contacts, consent records and conversations."],
        ["How we use it", "To provide the service you subscribe to. Customer data you store belongs to your organization and is used only to deliver your messages and reports."],
        ["WhatsApp and Meta", "Messages are sent through Meta's WhatsApp Business Platform under your own WhatsApp Business Account, subject to Meta's terms."],
        ["Security", "Data is encrypted in transit, sensitive tokens are encrypted at rest, and each organization's data is isolated."],
        ["Retention and deletion", "Retention periods for chat attachments and exports, and account deletion steps, will be listed here."],
        ["Contact", "Privacy questions can be sent through our contact page."],
      ]}
    />
  );
}

export function TermsPage() {
  return (
    <LegalPage
      title="Terms and Conditions"
      sections={[
        ["The service", "Zenvora provides software for managing WhatsApp Business communication. You connect and control your own WhatsApp Business Account."],
        ["Your responsibilities", "Message only people who have opted in, honour opt-outs, and follow Meta's WhatsApp Business policies and applicable laws."],
        ["Plans and fees", "Subscription fees cover Zenvora. Meta's messaging charges are separate and billed by Meta."],
        ["Fair use", "Unlimited stored contacts are subject to fair-use and anti-abuse safeguards."],
        ["Suspension", "We may suspend accounts that put the platform or recipients at risk, for example due to spam reports."],
        ["Changes", "We'll notify you of material changes to these terms."],
      ]}
    />
  );
}
