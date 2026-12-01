// Skid marks Classic / Clean (Nations and United Forever). Rust side: skidmarks.rs.
// Game under Program Files + TMLoader: Clean installs the TMLoader product "Skid Marks" (no admin, nothing
// written into the game folder; unverified whether TMLoader lays its GameData over the game, the card says so).
// The direct switch of the game file stays as the fallback ("Game files"; in Program Files one UAC prompt copies
// the known file, elevate.rs). A game file that is already Clean/Custom is shown as it is (mode "gameFolder"):
// the TMLoader product would be redundant, Classic goes the direct way.
import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Brush, ShieldCheck, Undo2 } from 'lucide-react';
import { isNative } from '../data/backend';
import { useT } from '../i18n';
import { tmlName, useHubState } from '../state';
import type { GameView } from '../data/types';
import { GpRow, GpSelect } from './GpRows';

interface TmlSkid { available: boolean; installed: boolean; profilesOn: string[]; profiles: string[] }
interface SkidState { mark: 'classic' | 'clean' | 'custom' | 'missing'; canClean: boolean; canRestore: boolean; protected?: boolean; tml?: TmlSkid; mode?: 'direct' | 'tml' | 'gameFolder' }

export function SkidMarks({ g }: { g: GameView }) {
  const t = useT();
  const hub = useHubState();
  const [st, setSt] = useState<SkidState | null>(null);
  const [busy, setBusy] = useState(false);
  const [direct, setDirect] = useState(false);
  useEffect(() => {
    if (isNative && g.installed && (g.id === 'tmnf' || g.id === 'tmuf')) invoke<SkidState | null>('skid_state', { game: g.id }).then(setSt).catch(() => setSt(null));
  }, [g.id, g.installed]);
  if (!st) return null;
  const run = async (cmd: string, args: Record<string, unknown>) => {
    setBusy(true);
    try { setSt(await invoke<SkidState>(cmd, { game: g.id, ...args })); } catch (e) { hub.toast({ ok: false, message: String(e) }); }
    setBusy(false);
  };
  // Program Files: the backend copies the known file with one UAC prompt.
  const set = (clean: boolean) => run('skid_set', { clean, admin: !!st.protected });
  const shield = st.protected ? <ShieldCheck size={14} /> : null;
  const tml = st.tml;

  // The choice is a select (Classic / Clean) in a normal setting row; what is not possible is disabled in it.
  const choice = (value: string, canClassic: boolean, canClean: boolean, onPick: (clean: boolean) => void) => (
    <GpSelect value={value} label={t('skid.title')} disabled={busy} title={st.protected ? t('v052.skid.adminTip') : undefined}
      onChange={(v) => onPick(v === 'clean')}
      options={[
        { value: 'classic', label: t('skid.classic') },
        { value: 'clean', label: t('skid.clean') },
        ...(value === 'custom' ? [{ value: 'custom', label: t('gp.skid.custom') }] : []),
      ].map((o) => ({ ...o, disabled: (o.value === 'classic' && (!canClassic || value === 'classic')) || (o.value === 'clean' && (!canClean || value === 'clean')) || o.value === 'custom' }))} />
  );

  // TMLoader is there, but the game file is already changed: say so, no redundant product.
  if (st.mode === 'gameFolder' && !direct) {
    return (
      <section className="panel gp-extra">
        <GpRow icon={<Brush size={18} />} label={t('skid.title')} tip={st.mark === 'clean' ? t('v052.skid.gameClean') : t('v052.skid.gameCustom')}>
          {choice(st.mark, st.canRestore, st.canClean, (clean) => void set(clean))}
        </GpRow>
        {tml?.installed && (
          <GpRow note={t('v052.skid.tmlRedundant')}>
            <button className="btn ghost sm" disabled={busy} onClick={() => void run('skid_tml_remove', {})}>{t('v052.skid.removeTml')}</button>
          </GpRow>
        )}
      </section>
    );
  }

  // TMLoader way: offered when the game sits in Program Files, TMLoader is there and the game file is Classic.
  if (st.mode === 'tml' && tml && !direct) {
    const want = tmlName(hub.profileFor(g.id));
    const profile = want && tml.profiles.includes(want) ? want : tml.profiles.includes('default') ? 'default' : tml.profiles[0];
    const on = tml.installed && !!profile && tml.profilesOn.includes(profile);
    return (
      <section className="panel gp-extra">
        <GpRow icon={<Brush size={18} />} label={t('skid.title')} tip={(on ? t('skid.tmlOn', { profile: profile ?? '' }) : t('skid.tmlText')) + ' ' + t('skid.tmlTest')}>
          {choice(on ? 'clean' : 'classic', on, !!st.canClean && !!profile, (clean) => void (clean ? run('skid_tml_install', { profiles: profile ? [profile] : [] }) : run('skid_tml_remove', {})))}
          <button className="btn ghost sm" onClick={() => setDirect(true)} title={t('skid.directTip')}>{t('skid.direct')}</button>
        </GpRow>
      </section>
    );
  }

  const note = st.mark === 'missing' ? t('skid.missing') : st.mark === 'custom' ? t('skid.custom') : !st.canClean && st.mark === 'classic' ? t('skid.noSource') : t('skid.text');
  return (
    <section className="panel gp-extra">
      <GpRow icon={<Brush size={18} />} label={t('skid.title')} tip={note + (st.protected ? ' ' + t('skid.admin') : '')}>
        {st.mark === 'custom' && st.canRestore && <button className="btn ghost sm" disabled={busy} onClick={() => void set(false)}>{shield ?? <Undo2 size={14} />} {t('skid.restore')}</button>}
        {st.mark !== 'missing' && choice(st.mark, st.canRestore, st.canClean, (clean) => void set(clean))}
        {direct && <button className="btn ghost sm" onClick={() => setDirect(false)}>{t('skid.useTml')}</button>}
      </GpRow>
    </section>
  );
}
