import type { ReactNode } from "react";
import { Icon, type IconName } from "../icons/Icon";

interface EmptyStateProps {
  icon: IconName;
  title: string;
  message: string;
  action?: ReactNode;
}

export function EmptyState({ icon, title, message, action }: EmptyStateProps) {
  return (
    <div className="empty-state">
      <span className="empty-icon">
        <Icon name={icon} />
      </span>
      <p className="empty-title">{title}</p>
      <p className="empty-message">{message}</p>
      {action}
    </div>
  );
}
