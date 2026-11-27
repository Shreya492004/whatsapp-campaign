import type { ReactNode } from "react";

/**
 * Renders WhatsApp text formatting for previews:
 * *bold*, _italic_, ~strikethrough~ and ```monospace```.
 * Markers must wrap non-space text on one line, like in WhatsApp.
 */
const PATTERN = /```([^`]+)```|\*([^*\s](?:[^*\n]*[^*\s])?)\*|_([^_\s](?:[^_\n]*[^_\s])?)_|~([^~\s](?:[^~\n]*[^~\s])?)~/g;

export function renderWhatsAppText(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  let last = 0;
  let key = 0;
  for (const m of text.matchAll(PATTERN)) {
    const start = m.index ?? 0;
    if (start > last) out.push(text.slice(last, start));
    if (m[1] !== undefined) out.push(<code key={key++}>{m[1]}</code>);
    else if (m[2] !== undefined) out.push(<strong key={key++}>{renderWhatsAppText(m[2])}</strong>);
    else if (m[3] !== undefined) out.push(<em key={key++}>{renderWhatsAppText(m[3])}</em>);
    else if (m[4] !== undefined) out.push(<s key={key++}>{renderWhatsAppText(m[4])}</s>);
    last = start + m[0].length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

/** Wraps the selected text in a textarea with a formatting marker and returns the new value. */
export function wrapSelection(el: HTMLTextAreaElement | null, value: string, marker: string): { value: string; caret: number } {
  const start = el?.selectionStart ?? value.length;
  const end = el?.selectionEnd ?? value.length;
  const selected = value.slice(start, end) || "text";
  const next = value.slice(0, start) + marker + selected + marker + value.slice(end);
  return { value: next, caret: start + marker.length + selected.length + marker.length };
}
