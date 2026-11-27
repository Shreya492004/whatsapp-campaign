import type { ReactNode } from "react";

/** One label/value row inside a <dl className="kv">. */
export function KV({ label, children }: { label: ReactNode; children: ReactNode }) {
  return (
    <div className="kv-row">
      <dt>{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}
