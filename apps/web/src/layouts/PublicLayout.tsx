import { useEffect, useState } from "react";
import { Link, NavLink, Outlet, useLocation } from "react-router";
import { Icon } from "../components/icons/Icon";
import { useSession } from "../context/SessionContext";
import "../features/public/public.css";

const NAV = [
  { to: "/features", label: "Features" },
  { to: "/use-cases", label: "Use cases" },
  { to: "/pricing", label: "Pricing" },
  { to: "/about", label: "About" },
  { to: "/faq", label: "FAQs" },
  { to: "/contact", label: "Contact" },
];

export function PublicLayout() {
  const { session } = useSession();
  const location = useLocation();
  const [menuOpen, setMenuOpen] = useState(false);

  useEffect(() => {
    setMenuOpen(false);
    window.scrollTo(0, 0);
  }, [location.pathname]);

  return (
    <div className="site">
      <a className="skip-link" href="#main">
        Skip to content
      </a>
      <header className="site-header">
        <div className="site-container site-header-inner">
          <Link to="/" className="brand">
            <span className="brand-mark" aria-hidden="true">
              <Icon name="chat" />
            </span>
            <span className="brand-name">Zenvora</span>
          </Link>
          <button className="icon-button site-menu-toggle" type="button" aria-expanded={menuOpen} aria-controls="site-nav" onClick={() => setMenuOpen(!menuOpen)}>
            <span className="visually-hidden">Menu</span>
            <Icon name="list" className="btn-icon" />
          </button>
          <nav id="site-nav" className={`site-nav${menuOpen ? " is-open" : ""}`} aria-label="Main">
            {NAV.map((n) => (
              <NavLink key={n.to} to={n.to}>
                {n.label}
              </NavLink>
            ))}
            <span className="site-nav-actions">
              {session ? (
                <Link className="btn btn-primary btn-md" to={session.kind === "staff" ? "/super" : "/app"}>
                  Go to workspace
                </Link>
              ) : (
                <>
                  <Link className="btn btn-ghost btn-md" to="/login">
                    Log in
                  </Link>
                  <Link className="btn btn-primary btn-md" to="/signup">
                    Start free trial
                  </Link>
                </>
              )}
            </span>
          </nav>
        </div>
      </header>

      <main id="main">
        <Outlet />
      </main>

      <footer className="site-footer">
        <div className="site-container footer-grid">
          <div>
            <Link to="/" className="brand">
              <span className="brand-mark" aria-hidden="true">
                <Icon name="chat" />
              </span>
              <span className="brand-name">Zenvora</span>
            </Link>
            <p className="muted-note footer-blurb">Customer messaging on the official WhatsApp Business Platform for growing teams.</p>
          </div>
          <nav aria-label="Product">
            <h2 className="footer-heading">Product</h2>
            <Link to="/features">Features</Link>
            <Link to="/pricing">Pricing</Link>
            <Link to="/use-cases">Use cases</Link>
          </nav>
          <nav aria-label="Company">
            <h2 className="footer-heading">Company</h2>
            <Link to="/about">About</Link>
            <Link to="/contact">Contact sales</Link>
            <Link to="/faq">FAQs</Link>
          </nav>
          <nav aria-label="Legal">
            <h2 className="footer-heading">Legal</h2>
            <Link to="/privacy">Privacy Policy</Link>
            <Link to="/terms">Terms and Conditions</Link>
          </nav>
        </div>
        <div className="site-container footer-bottom">
          <span>© {new Date().getFullYear()} Zenvora</span>
          <span>WhatsApp is a trademark of its owner. Zenvora uses the official WhatsApp Business Platform.</span>
        </div>
      </footer>
    </div>
  );
}
