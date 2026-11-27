import { Navigate, Outlet, useLocation, useNavigate } from "react-router";
import { Sidebar } from "../components/layout/Sidebar";
import { superAdminNavigation } from "../config/navigation";
import { useSession } from "../context/SessionContext";
import "../features/superadmin/superadmin.css";

/** Separate shell and identity from tenant roles (plan §8). */
export function SuperAdminLayout() {
  const { session, signOut } = useSession();
  const navigate = useNavigate();
  const location = useLocation();
  if (session?.kind !== "staff") return <Navigate to="/login" replace state={{ from: location.pathname }} />;

  return (
    <div className="app">
      <a className="skip-link" href="#main">
        Skip to content
      </a>
      <Sidebar
        variant="staff"
        menuItems={superAdminNavigation}
        userName={session.name}
        userCaption="Zenvora Super Admin"
        onSignOut={() => {
          signOut();
          navigate("/login");
        }}
      />
      <main className="main" id="main">
        <Outlet />
      </main>
    </div>
  );
}
