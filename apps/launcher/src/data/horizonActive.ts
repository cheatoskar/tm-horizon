// What the Home "Active mods" list shows for ESWC, Sunrise and Original: Horizon Client lives in the game folder
// there (not in a TMLoader profile), so the list asks the same status the Horizon card uses. One cached answer per
// game; the Horizon card pushes every status it loads, so a switch or an install shows up without a new call.
import { horizonPluginName, isHorizonModule } from '@tm-hub/shared';
import type { HhPlugin, HhStatus, HhTarget } from './backend';

/** The games whose Horizon Client is installed into the game folder (the others run it as a TMLoader product). */
export const HORIZON_LEGACY_GAMES = ['tmn-eswc', 'tm-sunrise', 'tm-original'];

export interface HorizonActive { version: string; plugins: { id: string; name: string; module: boolean }[] }

/** Horizon Client and its switched-on plugins (modules first), or null when the client is not installed and active
 * in that folder. */
export function horizonActive(st: Pick<HhStatus, 'installed' | 'loader'> & { plugins: Pick<HhPlugin, 'id' | 'name' | 'installed' | 'enabled'>[] } | null | undefined): HorizonActive | null {
  if (!st?.installed || st.loader !== 'horizon') return null;
  const on = st.plugins.filter((p) => p.installed && p.enabled).map((p) => ({ id: p.id, name: horizonPluginName(p.id, p.name), module: isHorizonModule(p.id) }));
  return { version: st.installed, plugins: [...on.filter((p) => p.module), ...on.filter((p) => !p.module)] };
}

/** The folder the Horizon card shows first: the saved install if it is one of the targets, else the first folder
 * that has the client, else the first target. */
export function pickHorizonDir(targets: Pick<HhTarget, 'dir' | 'kind' | 'hostInstalled'>[], saved?: string | null): string | null {
  const norm = (p: string) => p.replace(/[\\/]+/g, '/').toLowerCase();
  const picked = saved ? targets.find((x) => x.kind === 'install' && norm(x.dir) === norm(saved)) : undefined;
  return (picked ?? targets.find((x) => x.hostInstalled) ?? targets[0])?.dir ?? null;
}

const cache = new Map<string, HorizonActive | null>();
const asked = new Set<string>();
const listeners = new Set<() => void>();
let version = 0;
const bump = () => { version++; listeners.forEach((f) => f()); };

export const onHorizonActive = (f: () => void) => { listeners.add(f); return () => { listeners.delete(f); }; };
export const horizonActiveVersion = () => version;
export const horizonActiveOf = (game: string): HorizonActive | null => cache.get(game) ?? null;

/** The Horizon card reports each status it loaded (the folder it shows is the one the list should use). */
export function noteHorizonStatus(game: string, st: Parameters<typeof horizonActive>[0]) {
  cache.set(game, horizonActive(st));
  asked.add(game);
  bump();
}

/** Loads the answer once per game (until the card reports a newer one); failures leave the list without the client. */
export function ensureHorizonActive(game: string, load: () => Promise<Parameters<typeof horizonActive>[0]>) {
  if (asked.has(game)) return;
  asked.add(game);
  load().then((st) => { cache.set(game, horizonActive(st)); bump(); }).catch(() => { cache.set(game, null); bump(); });
}
