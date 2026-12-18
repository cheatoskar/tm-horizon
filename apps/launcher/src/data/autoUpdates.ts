// Which TMLoader mods the launcher updates by itself at start (Settings > "Auto-update mods", on by default;
// ui/ModUpdates.tsx runs it). Pure, tested in autoUpdates.test.ts.

/** The parts of a TMLoader profile and of a mod view (data/model.ts ModView) the rule needs. */
export interface DueProfile { mods: { id: string; version: string | null }[] }
export interface DueMod { id: string; type: string | null; updateAvailable: boolean; latest: string | null; remote?: { versions: { download?: string | null }[] } | null }

/**
 * TMLoader mods to update: switched on without a pinned version in at least one profile, a newer version with a
 * download on a server. Not programs, and not the Horizon Client ("Horizon Host"): it has its own update.
 */
export function tmlModsDue(profiles: DueProfile[], mods: DueMod[]): { id: string; version: string }[] {
  const used = new Set(profiles.flatMap((p) => p.mods.filter((m) => !m.version).map((m) => m.id)));
  return mods
    .filter((m) => used.has(m.id) && m.id !== 'Horizon Host' && m.type !== 'program' && m.updateAvailable && !!m.latest && !!m.remote?.versions[0]?.download)
    .map((m) => ({ id: m.id, version: m.latest! }));
}
