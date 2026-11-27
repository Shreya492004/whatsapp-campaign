import { ROLE_DESCRIPTIONS, ROLE_LABELS, ROLES } from "../../../types/roles";

/** Reference of what each organization role can do. */
export function RoleGuide() {
  return (
    <ul className="role-guide">
      {ROLES.map((role) => (
        <li key={role} className="role-guide-item">
          <span className="role-guide-title">{ROLE_LABELS[role]}</span>
          <span className="role-guide-description">{ROLE_DESCRIPTIONS[role]}</span>
        </li>
      ))}
    </ul>
  );
}
