import type { AuthSettings, HeaderFormat, TemplateButton, TemplateCategory, TemplateInput, TemplateVariable } from "../types/templates";

/**
 * Ready-made templates for any business, grouped by topic like a template
 * library. Copying one creates an editable draft. {{1}} is always the
 * customer's first name; other variables read a custom field that's created
 * on copy if the business doesn't have it yet.
 */

export type LibraryTopic =
  | "Order management"
  | "Shipping & delivery"
  | "Payments & billing"
  | "Account updates"
  | "Appointments & bookings"
  | "Events"
  | "Customer feedback"
  | "Customer support"
  | "Promotions & offers"
  | "Product updates"
  | "Re-engagement"
  | "Verification codes";

export interface LibraryTemplate extends Omit<TemplateInput, "language" | "accountId"> {
  id: string;
  title: string;
  description: string;
  topic: LibraryTopic;
}

type Var = [label: string, fieldKey: string, sample: string];

interface Options {
  header?: string;
  media?: Exclude<HeaderFormat, "none" | "text">;
  footer?: string;
  buttons?: TemplateButton[];
  vars?: Var[];
}

const MEDIA_SAMPLES: Record<string, string> = {
  image: "sample-image.jpg",
  video: "sample-video.mp4",
  document: "sample-document.pdf",
};

function tpl(
  id: string,
  category: Exclude<TemplateCategory, "authentication">,
  topic: LibraryTopic,
  title: string,
  description: string,
  name: string,
  body: string,
  o: Options = {},
): LibraryTemplate {
  const variables: TemplateVariable[] = [
    { index: 1, label: "Customer Name", source: "contact.name", sample: "Alex" },
    ...(o.vars ?? []).map(([label, key, sample], i) => ({ index: i + 2, label, source: `field.${key}`, sample })),
  ];
  const headerFormat: HeaderFormat = o.media ?? (o.header ? "text" : "none");
  return {
    id,
    category,
    topic,
    title,
    description,
    name,
    headerFormat,
    header: o.header ?? "",
    headerMediaName: o.media && o.media !== "location" ? MEDIA_SAMPLES[o.media] : null,
    body,
    footer: o.footer ?? "",
    buttons: o.buttons ?? [],
    variables,
    auth: null,
  };
}

function otp(id: string, title: string, description: string, name: string, auth: Partial<AuthSettings>): LibraryTemplate {
  return {
    id,
    category: "authentication",
    topic: "Verification codes",
    title,
    description,
    name,
    headerFormat: "none",
    header: "",
    headerMediaName: null,
    // Text is generated from the auth settings when the draft is created.
    body: "",
    footer: "",
    buttons: [],
    variables: [],
    auth: { delivery: "copy_code", addSecurityRecommendation: true, expiryMinutes: 10, packageName: "", signatureHash: "", ...auth },
  };
}

const reply = (text: string): TemplateButton => ({ type: "quick_reply", text, value: "" });
const optOut = (): TemplateButton => ({ type: "marketing_opt_out", text: "Stop promotions", value: "" });
const site = (text: string, value = "https://www.example.com"): TemplateButton => ({ type: "url", text, value });
const call = (text = "Call us", value = "+919876543210"): TemplateButton => ({ type: "phone", text, value });
const code = (value: string): TemplateButton => ({ type: "copy_code", text: "Copy offer code", value });

export const TEMPLATE_LIBRARY: LibraryTemplate[] = [
  // Order management
  tpl("order_confirmation", "utility", "Order management", "Order confirmation", "Confirm a new order with its number.", "order_confirmation",
    "Hi {{1}}, thank you for your order! Your order number is {{2}}. We'll let you know as soon as it's on its way.",
    { header: "Order confirmed", vars: [["Order number", "order_number", "ORD-10482"]], buttons: [site("View order")] }),
  tpl("order_update", "utility", "Order management", "Order status update", "Tell customers their order status changed.", "order_status_update",
    "Hi {{1}}, there's an update on order {{2}}. The current status is {{3}}. Reply here if you have any questions.",
    { vars: [["Order number", "order_number", "ORD-10482"], ["Order status", "order_status", "Packed"]] }),
  tpl("order_cancelled", "utility", "Order management", "Order cancelled", "Confirm a cancellation and refund timing.", "order_cancellation",
    "Hi {{1}}, your order {{2}} has been cancelled as requested. Any payment will be refunded to the original method within 5 to 7 working days.",
    { vars: [["Order number", "order_number", "ORD-10482"]] }),
  tpl("order_ready", "utility", "Order management", "Ready for pickup", "Let customers know their order is ready to collect.", "order_ready_pickup",
    "Hi {{1}}, good news! Your order {{2}} is ready for pickup at {{3}}. Please bring your order number when you visit.",
    { header: "Ready for pickup", vars: [["Order number", "order_number", "ORD-10482"], ["Pickup location", "pickup_location", "MG Road store"]], buttons: [reply("On my way"), reply("Pick up later")] }),

  // Shipping & delivery
  tpl("shipped", "utility", "Shipping & delivery", "Order shipped", "Share that an order has shipped with tracking.", "order_shipped",
    "Hi {{1}}, your order {{2}} has been shipped and is expected to arrive by {{3}}. Tap below to track it.",
    { header: "Your order is on the way", vars: [["Order number", "order_number", "ORD-10482"], ["Delivery date", "delivery_date", "Friday, 14 March"]], buttons: [site("Track order")] }),
  tpl("out_for_delivery", "utility", "Shipping & delivery", "Out for delivery", "Alert customers the delivery is arriving today.", "out_for_delivery",
    "Hi {{1}}, your order {{2}} is out for delivery and will reach you today. Please keep your phone handy for the delivery partner.",
    { vars: [["Order number", "order_number", "ORD-10482"]] }),
  tpl("delivered", "utility", "Shipping & delivery", "Delivered", "Confirm delivery and invite issues to be reported.", "order_delivered",
    "Hi {{1}}, your order {{2}} has been delivered. If anything is missing or damaged, reply here and we'll help right away.",
    { vars: [["Order number", "order_number", "ORD-10482"]], buttons: [reply("All good"), reply("Report a problem")] }),
  tpl("delivery_delayed", "utility", "Shipping & delivery", "Delivery delayed", "Apologise for a delay with a new date.", "delivery_delay",
    "Hi {{1}}, we're sorry, your order {{2}} is delayed. The new expected delivery date is {{3}}. Thank you for your patience.",
    { vars: [["Order number", "order_number", "ORD-10482"], ["Delivery date", "delivery_date", "Monday, 17 March"]] }),

  // Payments & billing
  tpl("payment_received", "utility", "Payments & billing", "Payment received", "Confirm a successful payment.", "payment_confirmation",
    "Hi {{1}}, we've received your payment of {{2}} for invoice {{3}}. Thank you for your business.",
    { header: "Payment received", vars: [["Amount", "amount", "₹2,499"], ["Invoice number", "invoice_number", "INV-2031"]] }),
  tpl("payment_reminder", "utility", "Payments & billing", "Payment reminder", "Remind customers about an upcoming due date.", "payment_due_reminder",
    "Hi {{1}}, this is a friendly reminder that payment of {{2}} is due on {{3}}. Please ignore this message if you've already paid.",
    { vars: [["Amount", "amount", "₹2,499"], ["Due date", "due_date", "20 March"]], buttons: [site("Pay now")] }),
  tpl("payment_failed", "utility", "Payments & billing", "Payment failed", "Ask customers to retry a failed payment.", "payment_failed",
    "Hi {{1}}, your payment for invoice {{2}} didn't go through. Please try again or use another payment method to avoid interruption.",
    { vars: [["Invoice number", "invoice_number", "INV-2031"]], buttons: [site("Retry payment")] }),
  tpl("invoice", "utility", "Payments & billing", "Invoice attached", "Send an invoice as a document.", "invoice_shared",
    "Hi {{1}}, please find your invoice {{2}} attached. Reply here if you have any questions about it.",
    { media: "document", vars: [["Invoice number", "invoice_number", "INV-2031"]] }),
  tpl("refund", "utility", "Payments & billing", "Refund processed", "Confirm that a refund was issued.", "refund_processed",
    "Hi {{1}}, your refund of {{2}} has been processed. It usually appears in your account within 5 to 7 working days.",
    { vars: [["Amount", "amount", "₹2,499"]] }),

  // Account updates
  tpl("welcome_account", "utility", "Account updates", "Account created", "Welcome someone who just signed up.", "account_created",
    "Hi {{1}}, your account has been created successfully. You can now log in and start using your benefits.",
    { header: "Welcome aboard", buttons: [site("Log in")] }),
  tpl("profile_updated", "utility", "Account updates", "Details updated", "Confirm a change to account details.", "account_details_updated",
    "Hi {{1}}, the details on your account were updated just now. If you didn't make this change, please contact us immediately.",
    { buttons: [call("Contact support")] }),
  tpl("renewal", "utility", "Account updates", "Membership renewal", "Remind customers that a plan or membership renews soon.", "membership_renewal",
    "Hi {{1}}, your membership renews on {{2}}. No action is needed if you'd like to continue. Reply here to make changes.",
    { vars: [["Renewal date", "renewal_date", "1 April"]], buttons: [reply("Keep it"), reply("Talk to us")] }),

  // Appointments & bookings
  tpl("appointment_confirmed", "utility", "Appointments & bookings", "Appointment confirmed", "Confirm a booked appointment.", "appointment_confirmation",
    "Hi {{1}}, your appointment is confirmed for {{2}}. We look forward to seeing you. Reply here if you need to reschedule.",
    { header: "Appointment confirmed", vars: [["Appointment time", "appointment_time", "Friday, 11:00 AM"]], buttons: [reply("Reschedule"), reply("Cancel")] }),
  tpl("appointment_reminder", "utility", "Appointments & bookings", "Appointment reminder", "Remind customers the day before.", "appointment_reminder",
    "Hi {{1}}, this is a reminder of your appointment on {{2}} at {{3}}. Please arrive a few minutes early.",
    { vars: [["Appointment time", "appointment_time", "Friday, 11:00 AM"], ["Location", "location", "our MG Road branch"]], buttons: [reply("Confirm"), reply("Reschedule")] }),
  tpl("appointment_location", "utility", "Appointments & bookings", "Directions to visit", "Share your location before a visit.", "visit_directions",
    "Hi {{1}}, here is our location for your visit on {{2}}. Tap the map for directions.",
    { media: "location", vars: [["Appointment time", "appointment_time", "Friday, 11:00 AM"]] }),
  tpl("booking_rescheduled", "utility", "Appointments & bookings", "Rescheduled", "Confirm a new date and time.", "appointment_rescheduled",
    "Hi {{1}}, your appointment has been moved to {{2}}. Reply here if this new time doesn't work for you.",
    { vars: [["Appointment time", "appointment_time", "Monday, 3:00 PM"]] }),
  tpl("missed_appointment", "utility", "Appointments & bookings", "Missed appointment", "Follow up after a no-show.", "missed_appointment",
    "Hi {{1}}, we missed you at your appointment today. Would you like to book a new time that suits you better?",
    { buttons: [reply("Book again"), reply("Not now")] }),

  // Events
  tpl("event_registration", "utility", "Events", "Registration confirmed", "Confirm an event registration.", "event_registration",
    "Hi {{1}}, you're registered for {{2}} on {{3}}. We'll send a reminder closer to the date.",
    { header: "You're registered", vars: [["Event name", "event_name", "Spring Showcase"], ["Event date", "event_date", "22 March, 6 PM"]] }),
  tpl("event_reminder", "utility", "Events", "Event reminder", "Remind attendees before an event.", "event_reminder",
    "Hi {{1}}, a reminder that {{2}} starts on {{3}}. We can't wait to see you there.",
    { vars: [["Event name", "event_name", "Spring Showcase"], ["Event date", "event_date", "22 March, 6 PM"]], buttons: [reply("I'll be there"), reply("Can't make it")] }),
  tpl("event_invite", "marketing", "Events", "Event invitation", "Invite customers to an upcoming event.", "event_invitation",
    "Hi {{1}}, you're invited to {{2}}! Join us for an evening of new launches and special offers. Tap below to save your spot.",
    { media: "image", vars: [["Event name", "event_name", "Spring Showcase"]], buttons: [site("Register now"), optOut()] }),

  // Customer feedback
  tpl("feedback_rating", "utility", "Customer feedback", "Rate your experience", "Ask for a quick rating after a purchase or visit.", "experience_rating",
    "Hi {{1}}, thank you for choosing us! How would you rate your recent experience with us?",
    { buttons: [reply("Excellent"), reply("Good"), reply("Could be better")] }),
  tpl("feedback_survey", "utility", "Customer feedback", "Short survey", "Link to a feedback form.", "feedback_survey",
    "Hi {{1}}, we'd love your feedback on your recent order. The survey takes less than two minutes to complete.",
    { buttons: [site("Take the survey")] }),
  tpl("review_request", "marketing", "Customer feedback", "Review request", "Ask happy customers for a public review.", "review_request",
    "Hi {{1}}, we're glad you enjoyed your experience! Would you share a quick review to help others find us?",
    { buttons: [site("Write a review"), optOut()] }),

  // Customer support
  tpl("ticket_created", "utility", "Customer support", "Support request received", "Acknowledge a new support request.", "support_ticket_created",
    "Hi {{1}}, we've received your request and created ticket {{2}}. Our team will get back to you within one working day.",
    { vars: [["Ticket number", "ticket_number", "TCK-5521"]] }),
  tpl("ticket_resolved", "utility", "Customer support", "Request resolved", "Close a support request and check satisfaction.", "support_ticket_resolved",
    "Hi {{1}}, your request {{2}} has been resolved. Was this helpful to you?",
    { vars: [["Ticket number", "ticket_number", "TCK-5521"]], buttons: [reply("Yes, thanks"), reply("I still need help")] }),
  tpl("callback", "utility", "Customer support", "Callback scheduled", "Confirm when your team will call back.", "callback_scheduled",
    "Hi {{1}}, one of our team members will call you on {{2}}. Reply here if you'd prefer a different time.",
    { vars: [["Callback time", "callback_time", "today at 4:00 PM"]] }),

  // Promotions & offers
  tpl("seasonal_sale", "marketing", "Promotions & offers", "Seasonal sale", "Announce a sale with an image banner.", "seasonal_sale",
    "Hi {{1}}, our seasonal sale is here! Enjoy special prices on our most popular items for a limited time only.",
    { media: "image", buttons: [site("Shop now"), optOut()] }),
  tpl("discount_code", "marketing", "Promotions & offers", "Discount code", "Share a discount code customers can copy.", "discount_code_offer",
    "Hi {{1}}, here's a special thank-you discount just for you. Use the code below at checkout before it expires.",
    { header: "A gift for you", buttons: [code("THANKYOU10"), site("Shop now")] }),
  tpl("birthday_offer", "marketing", "Promotions & offers", "Birthday offer", "Celebrate a customer's birthday.", "birthday_offer",
    "Happy birthday, {{1}}! To celebrate, we've added a special treat to your account. Visit us this month to enjoy it.",
    { footer: "Reply STOP to opt out" }),
  tpl("loyalty_points", "marketing", "Promotions & offers", "Loyalty points", "Tell customers about points they can use.", "loyalty_points_balance",
    "Hi {{1}}, you have {{2}} loyalty points waiting to be used. Redeem them on your next visit or order.",
    { vars: [["Loyalty points", "loyalty_points", "1,250"]], buttons: [site("Use my points"), optOut()] }),
  tpl("flash_sale_video", "marketing", "Promotions & offers", "Flash sale (video)", "Promote a short sale with a video.", "flash_sale_video",
    "Hi {{1}}, our flash sale ends tonight! Watch the video to see what's on offer, then shop before midnight.",
    { media: "video", buttons: [site("Shop the sale"), optOut()] }),

  // Product updates
  tpl("new_arrivals", "marketing", "Product updates", "New arrivals", "Show new products with an image.", "new_arrivals",
    "Hi {{1}}, fresh new arrivals have just landed in store and online. Be among the first to see them.",
    { media: "image", buttons: [site("See what's new"), optOut()] }),
  tpl("back_in_stock", "marketing", "Product updates", "Back in stock", "Tell interested customers an item is available again.", "back_in_stock",
    "Hi {{1}}, good news! {{2}} is back in stock. Order soon, as quantities are limited.",
    { vars: [["Product name", "product_name", "the classic tote bag"]], buttons: [site("Order now"), optOut()] }),
  tpl("catalog_document", "marketing", "Product updates", "Brochure or catalogue", "Share a PDF catalogue or price list.", "catalogue_share",
    "Hi {{1}}, here's our latest catalogue with new products and prices. Reply with any item you'd like to know more about.",
    { media: "document", buttons: [reply("Send me prices"), optOut()] }),

  // Re-engagement
  tpl("we_miss_you", "marketing", "Re-engagement", "We miss you", "Win back customers who haven't visited in a while.", "we_miss_you",
    "Hi {{1}}, it's been a while and we miss you! Come back this week and see what's new with us.",
    { buttons: [site("Visit us"), optOut()] }),
  tpl("cart_reminder", "marketing", "Re-engagement", "Items waiting", "Remind someone about items they left behind.", "items_waiting_reminder",
    "Hi {{1}}, you left some items in your cart. They're still waiting for you, so complete your order before they sell out.",
    { buttons: [site("Complete my order"), optOut()] }),
  tpl("welcome_new", "marketing", "Re-engagement", "Welcome message", "Greet new subscribers and share what to expect.", "welcome_message",
    "Hi {{1}}, welcome! Thanks for connecting with us on WhatsApp. We'll share updates and offers we think you'll love.",
    { buttons: [reply("Show me offers"), optOut()] }),

  // Verification codes (authentication)
  otp("otp_login", "Login code", "One-time code for signing in, with a Copy code button.", "login_code", {}),
  otp("otp_signup", "Sign-up verification", "Verify a phone number during sign-up.", "signup_verification", { expiryMinutes: 15 }),
  otp("otp_transaction", "Transaction approval", "Code to approve a payment or sensitive change.", "transaction_code", { expiryMinutes: 5 }),
  otp("otp_onetap", "One-tap autofill code", "Code your Android app fills in automatically.", "app_login_autofill", {
    delivery: "one_tap",
    packageName: "com.example.app",
    signatureHash: "K8a/AINcGX7",
  }),
];

export const LIBRARY_TOPICS = [...new Set(TEMPLATE_LIBRARY.map((t) => t.topic))];
