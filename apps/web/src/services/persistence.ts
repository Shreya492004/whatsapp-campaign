/**
 * DEMO ONLY: keeps the mock database in localStorage so businesses created
 * through sign-up survive a page reload. The real product stores everything
 * in PostgreSQL behind the API; delete this file when the backend exists.
 */

const KEY = "zenvora.demo.v2";
const SESSION_KEY = "zenvora.session";

export function loadSnapshot<T>(version: number): T | null {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as { version: number; data: T };
    return parsed.version === version ? parsed.data : null;
  } catch {
    return null;
  }
}

/** Set during a reset so the unloading page doesn't save its old data back. */
let resetting = false;

export function saveSnapshot<T>(version: number, data: T) {
  if (resetting) return;
  try {
    localStorage.setItem(KEY, JSON.stringify({ version, data }));
  } catch {
    // Storage full or unavailable (e.g. private mode): keep working in memory.
  }
}

/** Clears saved demo data and the signed-in session, then reloads at the login page. */
export function resetDemoData() {
  resetting = true;
  try {
    localStorage.removeItem(KEY);
    sessionStorage.removeItem(SESSION_KEY);
  } finally {
    window.location.assign("/login");
  }
}
