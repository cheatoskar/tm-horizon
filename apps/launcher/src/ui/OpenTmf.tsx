// OpenTMF on its game page and behind its Get button: install (GitHub release, checked in Rust), open
// folder, remove. OpenTMF updates itself and its mods from its own launcher, so there is no update here.
// Rust side: src-tauri/src/opentmf.rs. Nothing is downloaded or removed without a click.
import { useEffect, useState, useSyncExternalStore } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { AlertTriangle, Check, ExternalLink, FolderOpen, Gauge, Puzzle, Smartphone, SplitSquareHorizontal, Trash2, Video, WifiOff } from 'lucide-react';
import { backend, isNative } from '../data/backend';
import type { GameView } from '../data/types';
import { useI18n, useT } from '../i18n';
import { go, useHubState } from '../state';
import { onLinux } from './linuxOpen';
import { GetButton, ModIcon, SectionHead, Toggle } from './common';
import { hubPayload, onHubIndexChange } from '../data/hubIndex';
import { openTmfMods } from '../data/openTmfMods';
import { Lightbox } from '../pages/Gallery';

type HubState = ReturnType<typeof useHubState>;
type T = ReturnType<typeof useT>;
interface Status { supported: boolean; path: string | null; version: string | null; removable: boolean }

const PAGE = 'https://github.com/cheatoskar/OpenTMF';
/** Facts and numbers: OpenTMF's README (benchmark there: Ryzen 7 5700X, GTX 1080 Ti). */
const FEATURES = [Check, Gauge, SplitSquareHorizontal, Puzzle, Video, Smartphone];
const SHOTS = ['split-screen', 'race-bay', 'race-coast', 'tmvs-golden-hour'].map((n) => `/store-art/opentmf/shot-${n}.jpg`);

/** The Get button: asks once, then downloads and unpacks. */
export function askOpenTmf(hub: HubState, t: T, art: string | null) {
  if (onLinux()) { hub.toast({ ok: false, message: t('opentmf.noLinux') }); return; }
  if (!isNative) return;
  const done = () => hub.setBusy((b) => { const n = { ...b }; delete n.opentmf; return n; });
  hub.setConfirm({
    title: t('get.title', { game: 'OpenTMF' }), sheet: true, art, ok: t('common.download'),
    text: <><p>{t('opentmf.what')}</p><p className="dim small">{t('opentmf.from')}</p></>,
    onOk: async () => {
      hub.setBusy((b) => ({ ...b, opentmf: '0 %' }));
      try {
        const version = await invoke<string>('opentmf_install');
        await backend.rescan!();
        hub.toast({ message: t('opentmf.installed', { v: version.replace(/^v/, '') }) });
      } catch (e) { hub.toast({ ok: false, message: String(e) }); } finally { done(); }
    },
  });
}

interface Mode { id: string; name: Record<string, string>; text: Record<string, string>; picture: string | null; on: boolean }

/** The game modes the installed OpenTMF brings along (addons.json next to its exe). Older versions have none: no card. */
export function OpenTmfModes() {
  const hub = useHubState();
  const { t, lang } = useI18n();
  const [modes, setModes] = useState<Mode[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const load = () => invoke<Mode[]>('opentmf_modes').then(setModes).catch(() => setModes([]));
  useEffect(() => { if (isNative) void load(); }, [hub.snapshot]);
  if (!modes.length) return null;
  const say = (m: Record<string, string>) => m[lang] ?? m.en ?? '';
  const flip = async (m: Mode) => {
    setBusy(m.id);
    try { await invoke('opentmf_set_mode', { id: m.id, on: !m.on }); } catch (e) { hub.toast({ ok: false, message: String(e) }); } finally { await load(); setBusy(null); }
  };
  return (
    <section className="panel" id="opentmf-modes">
      <SectionHead title={t('opentmf.modes')} sub={t('opentmf.modesSub')} />
      <div className="otmf-modes">
        {modes.map((m) => (
          <div key={m.id} className="otmf-mode">
            {m.picture ? <img src={m.picture} alt="" /> : <div className="otmf-nopic" />}
            <div className="otmf-mode-head"><b>{say(m.name)}</b><Toggle on={m.on} busy={busy === m.id} label={say(m.name)} onChange={() => void flip(m)} /></div>
            <p className="dim small">{say(m.text)}</p>
          </div>
        ))}
      </div>
    </section>
  );
}

/** The plugins OpenTMF's own launcher offers, from the hub's index. Only shown here: two programs managing the same mods
 * would get in each other's way. */
export function OpenTmfMods() {
  const t = useT();
  const hub = useSyncExternalStore(onHubIndexChange, hubPayload);
  const mods = openTmfMods(hub?.opentmf, onLinux());
  if (!mods.length) return null;
  return (
    <section className="panel" id="opentmf-mods">
      <SectionHead title={t('opentmf.mods')} sub={t('opentmf.modsSub')} />
      <ul className="otmf-mods">
        {mods.map((m) => (
          <li key={m.id}>
            <ModIcon mod={{ name: m.name, icon: m.icon }} size={44} />
            <div><b>{m.name} <span className="dim small">{m.version}</span></b><span className="dim small">{m.text}</span></div>
            {m.page && <button className="btn ghost icon" title="GitHub" aria-label={`${m.name}: GitHub`} onClick={() => backend.openExternal(m.page!)}><ExternalLink size={14} /></button>}
          </li>
        ))}
      </ul>
    </section>
  );
}

export function OpenTmfCard({ g }: { g: GameView }) {
  const hub = useHubState();
  const t = useT();
  const [st, setSt] = useState<Status | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  // Asked again after every scan (installed, removed, started once: then the version is known).
  useEffect(() => { if (isNative) invoke<Status>('opentmf_status').then(setSt).catch(() => setSt(null)); }, [hub.snapshot]);
  const hasForever = !!hub.game('tmnf')?.installed || !!hub.game('tmuf')?.installed;
  const remove = () => hub.setConfirm({
    title: t('opentmf.removeTitle'), text: t('opentmf.removeText'), ok: t('common.remove'),
    onOk: async () => {
      setBusy(true);
      try { await invoke('opentmf_remove'); await backend.rescan!(); hub.toast({ message: t('opentmf.removed') }); } catch (e) { hub.toast({ ok: false, message: String(e) }); } finally { setBusy(false); }
    },
  });
  return (
    <section className="panel" id="opentmf">
      <SectionHead title="OpenTMF" sub={st?.version ?? undefined} />
      <p className="otmf-lead">{t('opentmf.what')}</p>
      <div className="hc-intro-shots">
        {SHOTS.map((s, i) => (
          <button key={s} className="hc-shot" onClick={() => setOpen(i)} aria-label={t('gallery.open')}><img src={s} alt="" loading="lazy" decoding="async" /></button>
        ))}
      </div>
      {open != null && <Lightbox list={SHOTS} index={open} setIndex={setOpen} />}
      <ul className="otmf-feats">
        {FEATURES.map((Icon, i) => (
          <li key={i}><Icon size={18} aria-hidden /><div><b>{t(`opentmf.f${i + 1}`)}</b><span className="dim small">{t(`opentmf.f${i + 1}Text`)}</span></div></li>
        ))}
      </ul>
      <p className="dim small"><WifiOff size={13} /> {t('opentmf.offline')}</p>
      {g.installed
        ? <p className="small"><Check size={13} className="ok-ic" /> {t('opentmf.self')}</p>
        : onLinux() && <p className="dim small">{t('opentmf.noLinux')}</p>}
      {!hasForever && (
        <p className="small"><AlertTriangle size={13} /> {t('opentmf.needs')} <button className="linkish small" onClick={() => go('game', 'tmnf')}>TrackMania Nations Forever</button></p>
      )}
      <div className="row-btns">
        {!g.installed && !onLinux() && <GetButton game={g} size="sm" />}
        {g.installed && isNative && g.install && <button className="btn ghost sm" onClick={() => backend.reveal?.(g.install!.path)}><FolderOpen size={14} /> {t('common.folder')}</button>}
        {g.installed && st?.removable && <button className="btn ghost sm" disabled={busy} onClick={remove}><Trash2 size={14} /> {t('common.remove')}</button>}
        <button className="btn ghost sm" onClick={() => backend.openExternal(PAGE)}><ExternalLink size={14} /> GitHub</button>
      </div>
    </section>
  );
}
