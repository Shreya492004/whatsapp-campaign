import type { ReactNode } from "react";
import { Link } from "react-router";
import { Icon } from "../../components/icons/Icon";
import "./auth.css";

export function AuthShell({ title, subtitle, children, footer }: { title: string; subtitle?: ReactNode; children: ReactNode; footer?: ReactNode }) {
  return (
    <div className="auth-page">
      <Link to="/" className="brand auth-brand">
        <span className="brand-mark" aria-hidden="true">
          <Icon name="chat" />
        </span>
        <span className="brand-name">Zenvora</span>
      </Link>
      <main className="auth-card" id="main">
        <h1 className="auth-title">{title}</h1>
        {subtitle && <p className="auth-subtitle">{subtitle}</p>}
        {children}
      </main>
      {footer && <p className="auth-footer">{footer}</p>}
    </div>
  );
}
