import { Icon } from "../../../components/icons/Icon";
import type { ConsentStatus, Tag } from "../../../types/contacts";

export interface ContactFilterValues {
  query: string;
  tagId: string;
  consent: ConsentStatus | "all";
  sort: "newest" | "oldest" | "name";
}

interface ContactFiltersProps {
  value: ContactFilterValues;
  tags: Tag[];
  onChange: (value: ContactFilterValues) => void;
}

export function ContactFilters({ value, tags, onChange }: ContactFiltersProps) {
  return (
    <div className="toolbar">
      <label className="search-field">
        <Icon name="search" className="btn-icon" />
        <span className="visually-hidden">Search contacts</span>
        <input
          type="search"
          placeholder="Search name, phone or email"
          value={value.query}
          onChange={(e) => onChange({ ...value, query: e.target.value })}
        />
      </label>
      <label>
        <span className="visually-hidden">Filter by tag</span>
        <select className="field-select" value={value.tagId} onChange={(e) => onChange({ ...value, tagId: e.target.value })}>
          <option value="all">All tags</option>
          <option value="default">Default (no tags)</option>
          {tags.map((t) => (
            <option key={t.id} value={t.id}>
              {t.name}
            </option>
          ))}
        </select>
      </label>
      <label>
        <span className="visually-hidden">Filter by consent</span>
        <select
          className="field-select"
          value={value.consent}
          onChange={(e) => onChange({ ...value, consent: e.target.value as ContactFilterValues["consent"] })}
        >
          <option value="all">Any consent</option>
          <option value="opted_in">Opted in</option>
          <option value="opted_out">Opted out</option>
          <option value="unknown">No consent</option>
        </select>
      </label>
      <label>
        <span className="visually-hidden">Sort</span>
        <select
          className="field-select"
          value={value.sort}
          onChange={(e) => onChange({ ...value, sort: e.target.value as ContactFilterValues["sort"] })}
        >
          <option value="newest">Newest first</option>
          <option value="oldest">Oldest first</option>
          <option value="name">Name A–Z</option>
        </select>
      </label>
    </div>
  );
}
