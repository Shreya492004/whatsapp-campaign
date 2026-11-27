import { Icon } from "../../../components/icons/Icon";

const requirements = [
  {
    title: "A Meta Business portfolio",
    detail: "You need admin access to the Meta Business portfolio that will own the WhatsApp Business Account.",
  },
  {
    title: "A phone number you control",
    detail:
      "It must receive an SMS or voice call for verification. A number already used in the WhatsApp or WhatsApp Business app must be migrated or deleted there first.",
  },
  {
    title: "A display name that matches your business",
    detail: "Meta reviews the display name shown to customers. It should clearly relate to your business.",
  },
  {
    title: "Business verification for higher limits",
    detail:
      "Unverified businesses start with a lower daily messaging limit. Verify your business in Meta Business Settings to raise it.",
  },
];

/** What a customer needs before starting Meta Embedded Signup. */
export function SetupGuide() {
  return (
    <div className="setup-guide">
      <ul className="checklist">
        {requirements.map((item) => (
          <li key={item.title}>
            <span className="checklist-icon" aria-hidden="true">
              <Icon name="check" className="btn-icon" />
            </span>
            <span>
              <span className="checklist-title">{item.title}</span>
              <span className="checklist-detail">{item.detail}</span>
            </span>
          </li>
        ))}
      </ul>

      <div className="guide-notes">
        <div className="guide-note">
          <Icon name="shield" className="btn-icon" />
          <p>
            <strong>Zenvora never asks for your Meta password.</strong> You sign in on Meta's own
            window and choose which business assets Zenvora may use. Access tokens are stored
            encrypted on our servers and are never shown in the browser.
          </p>
        </div>
        <div className="guide-note">
          <Icon name="card" className="btn-icon" />
          <p>
            <strong>Meta charges are separate.</strong> Your Zenvora subscription covers the
            platform. WhatsApp conversation and message charges are billed by Meta to the payment
            method on your WhatsApp Business Account.
          </p>
        </div>
      </div>
    </div>
  );
}
