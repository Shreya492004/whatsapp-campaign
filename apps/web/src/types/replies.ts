/** A reusable reply agents insert from the inbox composer (type "/" + shortcut). */
export interface SavedReply {
  id: string;
  /** Lowercase letters, digits and dashes, e.g. "price" → typed as "/price". */
  shortcut: string;
  title: string;
  /** May contain {name} and {first_name}, filled from the contact when inserted. */
  text: string;
  createdBy: string;
  updatedAt: string;
}
