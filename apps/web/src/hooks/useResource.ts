import { useCallback, useEffect, useState, type DependencyList } from "react";

export interface Resource<T> {
  data: T | null;
  loading: boolean;
  error: string | null;
  reload: () => Promise<void>;
}

/** Loads async data, re-running when deps change. A tiny stand-in for React Query. */
export function useResource<T>(load: () => Promise<T>, deps: DependencyList): Resource<T> {
  const [data, setData] = useState<T | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // eslint-disable-next-line react-hooks/exhaustive-deps
  const loader = useCallback(load, deps);

  const reload = useCallback(async () => {
    try {
      setData(await loader());
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Something went wrong while loading.");
    } finally {
      setLoading(false);
    }
  }, [loader]);

  useEffect(() => {
    setLoading(true);
    void reload();
  }, [reload]);

  return { data, loading, error, reload };
}

/** Re-runs reload on an interval while `active` is true (e.g. a campaign is sending). */
export function usePolling(reload: () => Promise<void>, active: boolean, intervalMs = 2000) {
  useEffect(() => {
    if (!active) return;
    const timer = setInterval(() => void reload(), intervalMs);
    return () => clearInterval(timer);
  }, [reload, active, intervalMs]);
}
