import { useCallback } from "react";
import { useToast } from "../components/common/Toast";

/** Runs a mutation and reports success or failure as a toast. Resolves true on success. */
export function useAction() {
  const toast = useToast();
  return useCallback(
    async (action: () => Promise<unknown>, success?: string | (() => string)): Promise<boolean> => {
      try {
        await action();
        // A function lets the message depend on what the action returned.
        if (success) toast(typeof success === "function" ? success() : success);
        return true;
      } catch (err) {
        toast(err instanceof Error ? err.message : "Something went wrong.", "error");
        return false;
      }
    },
    [toast],
  );
}

export function errorMessage(err: unknown, fallback = "Something went wrong."): string {
  return err instanceof Error ? err.message : fallback;
}
