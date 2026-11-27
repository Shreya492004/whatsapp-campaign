import type { ReactNode } from "react";

interface PageHeaderProps {
  breadcrumbs: string[];
  title: string;
  description?: string;
  actions?: ReactNode;
}

export function PageHeader({ breadcrumbs, title, description, actions }: PageHeaderProps) {
  return (
    <header className="page-header">
      <div>
        <nav aria-label="Breadcrumb">
          <ol className="breadcrumbs">
            {breadcrumbs.map((crumb, index) => (
              <li key={crumb} aria-current={index === breadcrumbs.length - 1 ? "page" : undefined}>
                {crumb}
              </li>
            ))}
          </ol>
        </nav>
        <h1 className="page-title">{title}</h1>
        {description && <p className="page-description">{description}</p>}
      </div>
      {actions && <div className="page-actions">{actions}</div>}
    </header>
  );
}
