// What the Home "Active mods" list shows for ESWC, Sunrise and Original: Horizon Client lives in the game folder
// there (not in a TMLoader profile), so the list asks the same status the Horizon card uses. One cached answer per
// game folder; the Horizon card pushes every status it loads, so a switch or an install shows up without a new call.
import { horizonPluginName, isHorizonModule } from '@tm-hub/shared';
import type { HhPlugin, HhStatus, ProxyMod } from './backend';

/** The games whose Horizon Client is installed into the game folder (the others run it as a TMLoader product). */
export const HORIZON_LEGACY_GAMES = ['tmn-eswc', 'tm-sunrise', 'tm-original'];

/** The client is one entry; its built-in modules are only named in its tooltip. Other plugins (Legacy Randomizer,
 * TMVS ...) are entries of their own. `version` is null for a client without an install record and without a
 * readable version. */
export interface HorizonActive { version: string | null; modules: { id: string; name: string }[]; plugins: { id: string; name: string }[] }

type ActiveStatus = Pick<HhStatus, 'installed' | 'loader'> & { hostRunning?: boolean; hostVersion?: string | null; plugins: Pick<HhPlugin, 'id' | 'name' | 'installed' | 'enabled'>[] };

/** Horizon Client with its switched-on modules and plugins, or null when it does not run in that folder: either the
 * install record and the loader say so, or (hand-copied client, no record) the loader and host.dll are there. */
export function horizonActive(st: ActiveStatus | null | undefined): HorizonActive | null {
  if (!st) return null;
  const recorded = !!st.installed && st.loader === 'horizon';
  if (!recorded && !(st.hostRunning && !st.installed)) return null;
  const on = st.plugins.filter((p) => p.installed && p.enabled).map((p) => ({ id: p.id, name: horizonPluginName(p.id, p.name) }));
  return { version: st.installed ?? st.hostVersion ?? null, modules: on.filter((p) => isHorizonModule(p.id)), plugins: on.filter((p) => !isHorizonModule(p.id)) };
}

/** The install folder a game starts: the picked one when it is still listed, else the first (as the native side does). */
export function pickInstallDir(paths: string[], saved?: string | null): string {
  return paths.find((d) => saved && norm(d) === norm(saved)) ?? paths[0] ?? '';
}

export interface LegacyActive { hz: HorizonActive | null; proxy: ProxyMod[]; count: number }

/** Everything that runs in the folder: the client (1, however many modules it has), its other plugins, then the
 * proxy-DLL mods (TM Vibrant Shaders ...). ESWC Autosave as a proxy mod is left out when the client runs (it is a
 * module of the client then). */
export function legacyActiveOf(hz: HorizonActive | null, proxy: Pick<ProxyMod, 'id'>[]): LegacyActive {
  const mods = (hz ? proxy.filter((m) => m.id !== 'ESWC Autosave') : proxy) as ProxyMod[];
  return { hz, proxy: mods, count: (hz ? 1 + hz.plugins.length : 0) + mods.length };
}

const norm = (p: string) => p.replace(/[\\/]+/g, '/').toLowerCase();

// One cached answer per game folder (the folder the game starts from, not the one the card happens to show).
const cache = new Map<string, HorizonActive | null>();
const asked = new Set<string>();
const listeners = new Set<() => void>();
let version = 0;
const bump = () => { version++; listeners.forEach((f) => f()); };

export const onHorizonActive = (f: () => void) => { listeners.add(f); return () => { listeners.delete(f); }; };
export const horizonActiveVersion = () => version;
export const horizonActiveOf = (dir: string): HorizonActive | null => cache.get(norm(dir)) ?? null;

/** The Horizon card reports each status it loaded (the list shows it when it is the folder the game starts). */
export function noteHorizonStatus(st: Parameters<typeof horizonActive>[0] & { dir: string }) {
  cache.set(norm(st.dir), horizonActive(st));
  asked.add(norm(st.dir));
  bump();
}

/** Loads the answer once per folder (until the card reports a newer one); failures leave the list without the client. */
export function ensureHorizonActive(dir: string, load: () => Promise<Parameters<typeof horizonActive>[0]>) {
  const k = norm(dir);
  if (asked.has(k)) return;
  asked.add(k);
  load().then((st) => { cache.set(k, horizonActive(st)); bump(); }).catch(() => { cache.set(k, null); bump(); });
}
