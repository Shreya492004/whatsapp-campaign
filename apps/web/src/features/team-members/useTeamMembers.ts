import { useCallback, useEffect, useState } from "react";
import { teamService } from "../../services/teamService";
import type { Role } from "../../types/roles";
import type { Actor, MemberStatus, TeamSnapshot } from "../../types/team";

/** Loads team data for the actor and exposes mutations that refresh it. */
export function useTeamMembers(actor: Actor) {
  const [data, setData] = useState<TeamSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    try {
      setData(await teamService.list(actor));
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Couldn't load team members.");
    } finally {
      setLoading(false);
    }
  }, [actor]);

  useEffect(() => {
    setLoading(true);
    void reload();
  }, [reload]);

  /** Runs a mutation, then refreshes. Errors propagate to the caller. */
  const mutate = useCallback(
    async (action: () => Promise<void>) => {
      await action();
      await reload();
    },
    [reload],
  );

  return {
    data,
    loading,
    error,
    reload,
    invite: (email: string, role: Role) => mutate(() => teamService.invite(actor, { email, role })),
    resendInvitation: (id: string) => mutate(() => teamService.resendInvitation(actor, id)),
    revokeInvitation: (id: string) => mutate(() => teamService.revokeInvitation(actor, id)),
    changeRole: (id: string, role: Role) => mutate(() => teamService.changeRole(actor, id, role)),
    setMemberStatus: (id: string, status: MemberStatus) =>
      mutate(() => teamService.setMemberStatus(actor, id, status)),
    removeMember: (id: string) => mutate(() => teamService.removeMember(actor, id)),
  };
}
