// What really runs in the folder of ESWC, Sunrise and Original (they have no TMLoader profile): Horizon Client with
// its switched-on modules, plus proxy-DLL mods next to the exe (TM Vibrant Shaders is the d3d9.dll). The Home list,
// its heading and the profile count read this one answer.
import { useEffect, useState, useSyncExternalStore } from 'react';
import { backend, type ProxyMod } from './backend';
import { ensureHorizonActive, HORIZON_LEGACY_GAMES, horizonActiveOf, horizonActiveVersion, legacyActiveOf, onHorizonActive, type LegacyActive } from './horizonActive';
import type { GameView } from './types';
import { useHubState } from '../state';
import { installsOf, useSelectedInstall } from '../ui/InstallPicker';

// The proxy-DLL scan reads the DLLs (d3d9.dll can be 9 MB): once per folder, shared by every caller.
const scans = new Map<string, Promise<ProxyMod[]>>();
const scanOf = (game: string, dir: string) => {
  const k = dir.toLowerCase();
  if (!scans.has(k)) scans.set(k, (backend.proxyMods?.(game) ?? Promise.resolve({ mods: [] })).then((s) => s.mods).catch(() => []));
  return scans.get(k)!;
};

/** The install folder the game starts from (the one picked in the install picker, not just the first listed), read
 * once per folder without blocking the page; null for other games. */
export function useLegacyActive(g: GameView): LegacyActive | null {
  useSyncExternalStore(onHorizonActive, horizonActiveVersion);
  const hub = useHubState();
  const [picked] = useSelectedInstall(g.id, installsOf(hub.snapshot, g.id).map((i) => i.path));
  const dir = picked || g.install?.path;
  const legacy = HORIZON_LEGACY_GAMES.includes(g.id) && g.installed && !!dir;
  const [proxy, setProxy] = useState<{ dir: string; mods: ProxyMod[] } | null>(null);
  useEffect(() => {
    if (!legacy || !dir) return;
    const h = backend.horizon;
    if (h) ensureHorizonActive(dir, () => h.status(g.id, dir));
    let live = true;
    void scanOf(g.id, dir).then((mods) => { if (live) setProxy({ dir, mods }); });
    return () => { live = false; };
  }, [g.id, dir, legacy]);
  if (!legacy || !dir) return null;
  return legacyActiveOf(horizonActiveOf(dir), proxy?.dir === dir ? proxy.mods : []);
}
