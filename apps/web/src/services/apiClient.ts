/**
 * HTTP client for the Rust API (/api/v1).
 *
 * - The access token lives only in memory. After a reload the first request
 *   gets a 401, the client refreshes through the httpOnly refresh cookie and
 *   retries once.
 * - Business routes send X-Org-Id for the active business.
 * - Failures throw Error(message) with the server's user-readable message,
 *   which the pages already show as-is.
 */

const BASE = "/api/v1";

let accessToken: string | null = null;
let activeOrgId: string | null = null;
let refreshing: Promise<boolean> | null = null;
let onSessionEnded: (() => void) | null = null;

export function setAccessToken(token: string | null) {
  accessToken = token;
}

export function setActiveOrg(orgId: string | null) {
  activeOrgId = orgId;
}

export function getActiveOrg(): string | null {
  return activeOrgId;
}

/** Called once when the session can't be refreshed (signed out elsewhere, expired). */
export function setSessionEndedHandler(handler: (() => void) | null) {
  onSessionEnded = handler;
}

export class ApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
    readonly code: string,
  ) {
    super(message);
  }
}

interface ErrorBody {
  error?: { code?: string; message?: string };
}

async function toError(res: Response): Promise<ApiError> {
  let body: ErrorBody | null = null;
  try {
    body = (await res.json()) as ErrorBody;
  } catch {
    body = null;
  }
  const message = body?.error?.message ?? (res.status >= 500 ? "Something went wrong on our side. Please try again." : "The request failed.");
  return new ApiError(message, res.status, body?.error?.code ?? "unknown");
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

async function refreshOnce(): Promise<boolean> {
  for (let attempt = 0; attempt < 2; attempt++) {
    const res = await fetch(`${BASE}/auth/refresh`, { method: "POST", credentials: "same-origin" });
    if (res.ok) {
      const body = (await res.json()) as { accessToken: string };
      accessToken = body.accessToken;
      return true;
    }
    const err = await toError(res);
    // Another tab rotated the cookie a moment ago; the browser now has the new one.
    if (err.code === "refresh_retry") {
      await sleep(250);
      continue;
    }
    return false;
  }
  return false;
}

/** Refreshes the access token; concurrent callers share one request. */
export function refreshAccessToken(): Promise<boolean> {
  refreshing ??= refreshOnce().finally(() => {
    refreshing = null;
  });
  return refreshing;
}

export interface RequestOptions {
  /** Send X-Org-Id (default true). */
  org?: boolean;
  /** Idempotency-Key for requests that must not run twice. */
  idempotencyKey?: string;
  /** Retry once after refreshing on 401 (default true; off for auth calls). */
  retryOn401?: boolean;
}

export async function request<T>(method: string, path: string, body?: unknown, options: RequestOptions = {}): Promise<T> {
  const { org = true, idempotencyKey, retryOn401 = true } = options;
  const send = () => {
    const headers: Record<string, string> = {};
    const raw = body instanceof Blob;
    if (body !== undefined) headers["Content-Type"] = raw ? body.type || "application/octet-stream" : "application/json";
    if (accessToken) headers.Authorization = `Bearer ${accessToken}`;
    if (org && activeOrgId) headers["X-Org-Id"] = activeOrgId;
    if (idempotencyKey) headers["Idempotency-Key"] = idempotencyKey;
    return fetch(`${BASE}${path}`, {
      method,
      headers,
      credentials: "same-origin",
      body: body === undefined ? undefined : raw ? (body as Blob) : JSON.stringify(body),
    });
  };

  let res = await send();
  if (res.status === 401 && retryOn401) {
    if (await refreshAccessToken()) {
      res = await send();
    } else {
      accessToken = null;
      onSessionEnded?.();
    }
  }
  if (!res.ok) throw await toError(res);
  if (res.status === 204) return undefined as T;
  const text = await res.text();
  return (text ? JSON.parse(text) : undefined) as T;
}

export const api = {
  get: <T>(path: string, options?: RequestOptions) => request<T>("GET", path, undefined, options),
  post: <T>(path: string, body?: unknown, options?: RequestOptions) => request<T>("POST", path, body ?? {}, options),
  put: <T>(path: string, body?: unknown, options?: RequestOptions) => request<T>("PUT", path, body ?? {}, options),
  patch: <T>(path: string, body?: unknown, options?: RequestOptions) => request<T>("PATCH", path, body ?? {}, options),
  delete: <T>(path: string, options?: RequestOptions) => request<T>("DELETE", path, undefined, options),
  /** Sends a file as the raw request body (POST). */
  upload: <T>(path: string, file: Blob, options?: RequestOptions) => request<T>("POST", path, file, options),
};
