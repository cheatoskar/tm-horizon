// Which profiles play mode and TAS mode list, and profile names. Pure helpers, unit-tested in
// profileMode.test.ts (state.tsx re-exports them).
import type { Profile } from './types';

/** TAS tools are offline only (TMX rules): profiles with TMInterface on. */
export const isTasProfile = (p: Profile | null | undefined) => !!p?.mods.some((m) => m.id === 'TMInterface');

export type HubMode = 'play' | 'tas';

/** Whether a profile can be used in the current mode (only Forever profiles are split by mode). */
export const profileFits = (p: Profile, mode: HubMode) => p.game !== 'forever' || (mode === 'tas' ? isTasProfile(p) : !isTasProfile(p));

/** A profile play mode lists but cannot start: it has TMInterface, so it runs in TAS mode only. */
export const tasOnly = (p: Profile, mode: HubMode) => mode === 'play' && p.game === 'forever' && isTasProfile(p);

/** What a profile list shows: the usable profiles, plus the TAS-only ones (marked) in play mode.
 * TAS mode still lists only profiles with TMInterface. */
export const profilesShown = (profiles: readonly Profile[], mode: HubMode) => profiles.filter((p) => profileFits(p, mode) || tasOnly(p, mode));

/** The profile with this name, ignoring case (TMLoader's profile files are case-insensitive on Windows). */
export const findProfileName = (names: readonly string[], name: string): string | null => {
  const k = name.trim().toLowerCase();
  return names.find((n) => n.trim().toLowerCase() === k) ?? null;
};

/** `base`, or `base 2`, `base 3`... when taken (case-insensitive). */
export const freeProfileName = (names: readonly string[], base: string): string => {
  let n = 1;
  let name = base;
  while (findProfileName(names, name)) name = `${base} ${++n}`;
  return name;
};

/** The backend refuses a taken name with "exists: <name of the existing profile>". */
export const existsName = (message: string | null | undefined): string | null => {
  const m = /^exists: (.+)$/.exec(message ?? '');
  return m ? m[1] : null;
};
