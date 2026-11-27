import type { IconName } from "../../components/icons/Icon";

export const FEATURES: { icon: IconName; title: string; body: string; points: string[] }[] = [
  {
    icon: "chat",
    title: "Official WhatsApp connection",
    body: "Connect your own WhatsApp Business Account through Meta's secure sign-up. We never ask for your Meta password.",
    points: ["Meta Embedded Signup", "Multiple numbers on higher plans", "Connection health and reconnect alerts"],
  },
  {
    icon: "contact",
    title: "Contacts with consent built in",
    body: "Keep customer records with tags, custom fields and a clear opt-in record for every contact.",
    points: ["CSV import and export", "Duplicate detection by phone number", "Opt-outs suppressed automatically"],
  },
  {
    icon: "file",
    title: "Templates without the jargon",
    body: "Write messages with friendly variables like Customer Name. We handle Meta's {{1}} placeholders for you.",
    points: ["Live preview with real contacts", "Submit to Meta in one click", "Approval status kept in sync"],
  },
  {
    icon: "send",
    title: "Campaigns that respect the rules",
    body: "Send approved templates to the right audience, now or on a schedule, with only opted-in contacts included.",
    points: ["Eligibility check before sending", "Scheduling with timezones", "Delivery and read tracking"],
  },
  {
    icon: "inbox",
    title: "A shared team inbox",
    body: "Every agent has their own login. Assign conversations, leave internal notes and resolve chats together.",
    points: ["Assignment and statuses", "Internal notes never sent to customers", "24-hour window guidance"],
  },
  {
    icon: "zap",
    title: "Automation for the basics",
    body: "Welcome messages, keyword replies, after-hours responses and routing, with loop prevention built in.",
    points: ["Business-hours replies", "Round-robin assignment", "Run history for every rule"],
  },
  {
    icon: "chart",
    title: "Honest analytics",
    body: "Sent, delivered, read and failed, from Meta's own status events, plus contact growth and agent workload.",
    points: ["Filter by date, number or campaign", "CSV export", "Clear labels, no inflated conversions"],
  },
  {
    icon: "users",
    title: "Roles and permissions",
    body: "Owner, Admin, Marketer, Agent and Viewer roles, so everyone sees exactly what they need.",
    points: ["Invite by email", "Seat limits per plan", "Audit log of every change"],
  },
];

export const USE_CASES: { title: string; body: string; examples: string[] }[] = [
  { title: "Professional services", body: "Client updates, document requests and appointment follow-ups for agencies, consultants and firms.", examples: ["Request received and next steps", "Document or payment reminders", "Feedback after the work is done"] },
  { title: "Retail & e-commerce", body: "Order updates, back-in-stock alerts and offers for customers who opted in.", examples: ["Order shipped and delivered updates", "Festive sale announcements", "Support for returns in the team inbox"] },
  { title: "Education", body: "Admissions follow-ups, class reminders and parent communication.", examples: ["Enquiry follow-up from counsellors", "Fee reminders", "Event and exam schedules"] },
  { title: "Healthcare clinics", body: "Appointment reminders and front-desk replies. No medical advice over automation.", examples: ["Appointment confirmations", "Clinic timings after hours", "Report-ready notifications"] },
  { title: "Real estate", body: "Lead qualification and site-visit coordination for sales teams.", examples: ["Instant reply to property enquiries", "Site visit reminders", "Round-robin lead assignment"] },
  { title: "Local services", body: "Quotes, scheduling and follow-ups for service businesses.", examples: ["Quote requests by keyword", "Technician visit reminders", "Review requests after service"] },
];

export const FAQS: { q: string; a: string }[] = [
  { q: "Do I need my own WhatsApp Business Account?", a: "Yes. Each business connects its own WhatsApp Business Account through Meta's Embedded Signup inside Zenvora. You stay the owner of your number and data." },
  { q: "Will you ask for my Facebook or Meta password?", a: "Never. You sign in on Meta's own window and choose which business assets Zenvora may use. We store only the access Meta grants, encrypted." },
  { q: "Are WhatsApp message charges included in my plan?", a: "No. Your Zenvora subscription pays for the platform. Meta charges for WhatsApp messages separately, billed to the payment method on your WhatsApp Business Account." },
  { q: "What does \"unlimited contacts\" mean?", a: "You can store as many contact records as you need, subject to fair use. It doesn't mean unlimited messages; messages are limited by Meta's rules and charges." },
  { q: "Can I message anyone in my contact list?", a: "Only people who have agreed to receive WhatsApp messages from you. Zenvora records consent and automatically excludes anyone who opted out." },
  { q: "What is the 24-hour window?", a: "After a customer messages you, you can reply freely for 24 hours. Outside that window, WhatsApp only allows approved templates. Zenvora guides your team on this in the inbox." },
  { q: "Can my team share one login?", a: "No, and they don't need to. Each team member gets their own login and role, so you can see who did what." },
  { q: "What happens if I downgrade?", a: "Your data is kept. If you're above the new plan's limits, you just can't add more until you're under them." },
];
