import { NavLink } from "react-router";
import type { MenuItem } from "../../config/navigation";
import { Avatar } from "../common/Avatar";
import { Icon } from "../icons/Icon";
import type { ReactNode } from "react";

interface SidebarProps {
  menuItems: MenuItem[];
  userName: string;
  userCaption: string;
  /** Extra controls between the brand and the menu (e.g. the demo role switcher). */
  top?: ReactNode;
  badges?: Record<string, number>;
  onSignOut: () => void;
  variant?: "org" | "staff";
}

export function Sidebar({ menuItems, userName, userCaption, top, badges = {}, onSignOut, variant = "org" }: SidebarProps) {
  return (
    <aside className={`sidebar${variant === "staff" ? " sidebar-staff" : ""}`} aria-label="Workspace sidebar">
      <NavLink to={variant === "staff" ? "/super" : "/app"} className="brand">
        <span className="brand-mark" aria-hidden="true">
          <Icon name="chat" />
        </span>
        <span className="brand-name">Zenvora{variant === "staff" && <span className="brand-sub"> Platform</span>}</span>
      </NavLink>

      {top}

      <p className="section-label" id="nav-heading">
        {variant === "staff" ? "Super Admin" : "Workspace"}
      </p>
      <nav aria-labelledby="nav-heading">
        <ul className="nav-list">
          {menuItems.map((item) => (
            <li key={item.path + item.label}>
              <NavLink
                className="nav-link"
                to={item.path}
                // Exact match only when a sibling item lives under this path (e.g. /app/contacts/lists).
                end={menuItems.some((other) => other !== item && other.path.startsWith(`${item.path}/`)) || item.path.split("/").length <= 2}
              >
                <Icon name={item.icon} />
                <span className="nav-text">{item.label}</span>
                {badges[item.path] ? (
                  <span className="nav-count" aria-label={`${badges[item.path]} unread`}>
                    {badges[item.path]}
                  </span>
                ) : (
                  item.badge && <span className="nav-badge">{item.badge}</span>
                )}
              </NavLink>
            </li>
          ))}
        </ul>
      </nav>

      <div className="sidebar-footer">
        <div className="profile">
          <Avatar name={userName} />
          <div className="profile-copy">
            <div className="profile-name">{userName}</div>
            <div className="profile-role">{userCaption}</div>
          </div>
          <button className="icon-button signout" type="button" onClick={onSignOut} aria-label="Sign out" title="Sign out">
            <Icon name="logout" className="btn-icon" />
          </button>
        </div>
      </div>
    </aside>
  );
}
