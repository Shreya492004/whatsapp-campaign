import { ROLE_DESCRIPTIONS, ROLE_LABELS, type Role } from "../../../types/roles";

interface RoleSelectorProps {
  name: string;
  roles: Role[];
  value: Role;
  onChange: (role: Role) => void;
}

/** Radio cards so each role's description is visible before choosing. */
export function RoleSelector({ name, roles, value, onChange }: RoleSelectorProps) {
  return (
    <fieldset className="role-options">
      <legend className="field-label">Role</legend>
      {roles.map((role) => (
        <label key={role} className="role-option">
          <input
            type="radio"
            name={name}
            value={role}
            checked={value === role}
            onChange={() => onChange(role)}
          />
          <span>
            <span className="role-option-title">{ROLE_LABELS[role]}</span>
            <span className="role-option-description">{ROLE_DESCRIPTIONS[role]}</span>
          </span>
        </label>
      ))}
    </fieldset>
  );
}
