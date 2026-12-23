// OpenTMF's plugins from the hub's signed index (its `opentmf` block, packages/shared/src/hub.ts), for the overview on
// OpenTMF's game page. Shown only: OpenTMF's own launcher installs, switches and updates them.
import type { HubOpentmfIndex } from '@tm-hub/shared/hub';

export interface OpenTmfMod { id: string; name: string; version: string; text: string; icon: string | null; page: string | null }

const newer = (a: string, b: string) => a.localeCompare(b, 'en', { numeric: true }) > 0;

/** The plugins with a package for this PC, newest version each, by name. */
export function openTmfMods(index: HubOpentmfIndex | undefined, linux = false): OpenTmfMod[] {
  const here = linux ? 'linux-x64' : 'windows-x64';
  return Object.entries(index?.products ?? {}).flatMap(([id, p]) => {
    let version = '';
    for (const [key, v] of Object.entries(p.versions ?? {})) {
      const n = key.split('+')[0];
      if ((v.platform === here || v.platform === 'any') && (!version || newer(n, version))) version = n;
    }
    if (!version) return [];
    const page = /^https:\/\/github\.com\/[\w.-]+\/[\w.-]+$/.test(p.homepage ?? '') ? p.homepage : null;
    return [{ id, name: p.name, version, text: p.description, icon: p.icon_link ?? null, page }];
  }).sort((a, b) => a.name.localeCompare(b.name, 'en'));
}
