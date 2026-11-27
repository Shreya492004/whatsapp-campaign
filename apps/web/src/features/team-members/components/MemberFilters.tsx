import { Icon } from "../../../components/icons/Icon";
import { ROLE_LABELS, ROLES, type Role } from "../../../types/roles";
import type { MemberStatus } from "../../../types/team";

export interface MemberFilterValues {
  query: string;
  role: Role | "all";
  status: MemberStatus | "all";
}

interface MemberFiltersProps {
  value: MemberFilterValues;
  onChange: (value: MemberFilterValues) => void;
}

export function MemberFilters({ value, onChange }: MemberFiltersProps) {
  return (
    <div className="toolbar">
      <label className="search-field">
        <Icon name="search" className="btn-icon" />
        <span className="visually-hidden">Search members</span>
        <input
          type="search"
          placeholder="Search by name or email"
          value={value.query}
          onChange={(event) => onChange({ ...value, query: event.target.value })}
        />
      </label>
      <label>
        <span className="visually-hidden">Filter by role</span>
        <select
          className="field-select"
          value={value.role}
          onChange={(event) => onChange({ ...value, role: event.target.value as MemberFilterValues["role"] })}
        >
          <option value="all">All roles</option>
          {ROLES.map((role) => (
            <option key={role} value={role}>
              {ROLE_LABELS[role]}
            </option>
          ))}
        </select>
      </label>
      <label>
        <span className="visually-hidden">Filter by status</span>
        <select
          className="field-select"
          value={value.status}
          onChange={(event) =>
            onChange({ ...value, status: event.target.value as MemberFilterValues["status"] })
          }
        >
          <option value="all">All statuses</option>
          <option value="active">Active</option>
          <option value="deactivated">Deactivated</option>
        </select>
      </label>
    </div>
  );
}
