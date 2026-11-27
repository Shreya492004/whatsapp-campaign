import { useMemo, useState } from "react";
import { Badge } from "../../../components/common/Badge";
import { Button } from "../../../components/common/Button";
import { Modal } from "../../../components/common/Modal";
import { Icon } from "../../../components/icons/Icon";
import { LIBRARY_TOPICS, TEMPLATE_LIBRARY, type LibraryTemplate, type LibraryTopic } from "../../../config/templateLibrary";
import { errorMessage } from "../../../hooks/useAction";
import { fillPlaceholders } from "../../../services/audience";
import { authContent } from "../../../services/templateRules";
import type { TemplateCategory } from "../../../types/templates";
import { CATEGORY_LABELS, HEADER_LABELS } from "../templateMeta";
import { TemplatePreview } from "./TemplatePreview";

interface TemplateLibraryModalProps {
  open: boolean;
  onClose: () => void;
  onCopy: (starter: LibraryTemplate) => Promise<void>;
}

/** Ready-made templates grouped by topic. Copying one creates an editable draft. */
export function TemplateLibraryModal({ open, onClose, onCopy }: TemplateLibraryModalProps) {
  return (
    <Modal
      open={open}
      title="Browse template library"
      description="Start from a ready-made template, then edit it before submitting for review."
      onClose={onClose}
      variant="wide"
    >
      <Library onClose={onClose} onCopy={onCopy} />
    </Modal>
  );
}

/** Text a library template shows, with auth wording generated and samples filled in. */
function resolved(t: LibraryTemplate) {
  const content = t.auth ? { ...t, ...authContent(t.auth) } : t;
  return { ...content, body: fillPlaceholders(content.body, Object.fromEntries(content.variables.map((v) => [v.index, v.sample]))) };
}

function Library({ onClose, onCopy }: Omit<TemplateLibraryModalProps, "open">) {
  const [category, setCategory] = useState<TemplateCategory | "all">("all");
  const [topic, setTopic] = useState<LibraryTopic | "all">("all");
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<LibraryTemplate | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const rows = useMemo(() => {
    const q = query.trim().toLowerCase();
    return TEMPLATE_LIBRARY.filter(
      (t) =>
        (category === "all" || t.category === category) &&
        (topic === "all" || t.topic === topic) &&
        (!q || `${t.title} ${t.description} ${t.body} ${t.topic}`.toLowerCase().includes(q)),
    );
  }, [category, topic, query]);

  async function use(t: LibraryTemplate) {
    setBusy(true);
    setError(null);
    try {
      await onCopy(t);
      onClose();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  if (selected) {
    const r = resolved(selected);
    return (
      <div className="library-detail">
        <div className="stack">
          <Button size="sm" variant="ghost" icon="arrowLeft" onClick={() => setSelected(null)}>
            All templates
          </Button>
          <div>
            <h3 className="panel-title">{selected.title}</h3>
            <p className="muted-note">{selected.description}</p>
          </div>
          <dl className="kv">
            <div className="kv-row">
              <dt>Category</dt>
              <dd>{CATEGORY_LABELS[selected.category]}</dd>
            </div>
            <div className="kv-row">
              <dt>Topic</dt>
              <dd>{selected.topic}</dd>
            </div>
            <div className="kv-row">
              <dt>Header</dt>
              <dd>{HEADER_LABELS[selected.headerFormat]}</dd>
            </div>
            <div className="kv-row">
              <dt>Variables</dt>
              <dd>{r.variables.map((v) => `{{${v.index}}} ${v.label}`).join(", ") || "None"}</dd>
            </div>
          </dl>
          {r.variables.some((v) => v.source.startsWith("field.")) && (
            <p className="field-hint">Custom fields used by variables (for example "{r.variables.find((v) => v.source.startsWith("field."))?.label}") are added to Contacts if you don't have them yet.</p>
          )}
          {error && (
            <p className="alert alert-danger" role="alert">
              {error}
            </p>
          )}
          <Button variant="primary" loading={busy} onClick={() => use(selected)}>
            Use this template
          </Button>
        </div>
        <TemplatePreview headerFormat={r.headerFormat} header={r.header} headerMediaName={r.headerMediaName} body={r.body} footer={r.footer} buttons={r.buttons} businessName="Your business" />
      </div>
    );
  }

  return (
    <div className="stack">
      <div className="library-filters">
        <div className="segmented" role="radiogroup" aria-label="Category">
          {(["all", "marketing", "utility", "authentication"] as const).map((c) => (
            <button key={c} type="button" role="radio" aria-checked={category === c} onClick={() => setCategory(c)}>
              {c === "all" ? "All" : CATEGORY_LABELS[c]}
            </button>
          ))}
        </div>
        <select className="field-select" aria-label="Topic" value={topic} onChange={(e) => setTopic(e.target.value as LibraryTopic | "all")}>
          <option value="all">All topics</option>
          {LIBRARY_TOPICS.map((t) => (
            <option key={t} value={t}>
              {t}
            </option>
          ))}
        </select>
        <label className="search-field">
          <Icon name="search" className="btn-icon" />
          <span className="visually-hidden">Search templates</span>
          <input type="search" placeholder="Search templates" value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
      </div>
      <p className="muted-note">{rows.length} templates</p>
      {rows.length === 0 ? (
        <p className="muted-note">No templates match. Try another topic or search.</p>
      ) : (
        <ul className="library-grid">
          {rows.map((t) => {
            const r = resolved(t);
            return (
              <li key={t.id}>
                <button type="button" className="library-item" onClick={() => setSelected(t)}>
                  <span className="library-head">
                    <span className="member-name">{t.title}</span>
                    <Badge tone={t.category === "marketing" ? "brand" : t.category === "authentication" ? "warning" : "neutral"}>{CATEGORY_LABELS[t.category]}</Badge>
                  </span>
                  <span className="muted-note">{t.topic}</span>
                  {t.headerFormat !== "none" && t.headerFormat !== "text" && (
                    <span className="library-media">
                      <Icon name={t.headerFormat === "video" ? "play" : t.headerFormat === "document" ? "file" : t.headerFormat === "location" ? "globe" : "upload"} className="btn-icon" />
                      {HEADER_LABELS[t.headerFormat]} header
                    </span>
                  )}
                  <span className="library-body">{r.body}</span>
                  {r.buttons.length > 0 && <span className="library-buttons">{r.buttons.map((b) => b.text).join(" · ")}</span>}
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
