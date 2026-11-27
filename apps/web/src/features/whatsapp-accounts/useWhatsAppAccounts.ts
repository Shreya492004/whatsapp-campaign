import { useCallback, useEffect, useState } from "react";
import { whatsappService } from "../../services/whatsappService";
import type { Actor } from "../../types/team";
import type { SignupResult, WhatsAppSnapshot } from "../../types/whatsapp";

/** Loads WhatsApp accounts for the actor and exposes mutations that refresh them. */
export function useWhatsAppAccounts(actor: Actor) {
  const [data, setData] = useState<WhatsAppSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    try {
      setData(await whatsappService.list(actor));
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Couldn't load WhatsApp accounts.");
    } finally {
      setLoading(false);
    }
  }, [actor]);

  useEffect(() => {
    setLoading(true);
    void reload();
  }, [reload]);

  const mutate = useCallback(
    async <T,>(action: () => Promise<T>): Promise<T> => {
      const result = await action();
      await reload();
      return result;
    },
    [reload],
  );

  return {
    data,
    loading,
    error,
    reload,
    connect: (result: SignupResult) => mutate(() => whatsappService.connect(actor, result)),
    reconnect: (id: string) => mutate(() => whatsappService.reconnect(actor, id)),
    setDefault: (id: string) => mutate(() => whatsappService.setDefault(actor, id)),
    disconnect: (id: string) => mutate(() => whatsappService.disconnect(actor, id)),
  };
}
