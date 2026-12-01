// The Servers page shows the hub's rows (data/tmfServers.ts) and, below them, the servers the launcher asks
// itself (data/serverQuery.ts). A server that is in both lists is shown once: in the launcher's own list, which
// carries the fresh answer. Pure, so it can be unit tested (serverMerge.test.ts).

/** Lower case, no spaces: how addresses and logins are compared. */
const norm = (s: string | null | undefined) => (s ?? '').trim().toLowerCase();

export interface Answered { address: string; login?: string | null }
interface HubLike { game?: string | null; address?: string | null; login?: string | null; source: string }

/** Hub rows of the Forever/ESWC query games minus those the launcher's own query already shows (same address,
 * or same login on the same game). Other rows (community, ManiaPlanet, TM2020) stay. */
export function withoutAnswered<T extends HubLike>(hub: T[], answered: Record<string, Answered[]>): T[] {
  const addr = new Map<string, Set<string>>();
  const login = new Map<string, Set<string>>();
  for (const [g, list] of Object.entries(answered)) {
    addr.set(g, new Set(list.map((a) => norm(a.address)).filter(Boolean)));
    login.set(g, new Set(list.map((a) => norm(a.login)).filter(Boolean)));
  }
  return hub.filter((s) => {
    if (s.source !== 'hub-poll' && s.source !== 'tmf-master') return true;
    const g = s.game ?? '';
    const a = norm(s.address), l = norm(s.login);
    return !((a && addr.get(g)?.has(a)) || (l && login.get(g)?.has(l)));
  });
}
