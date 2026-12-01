// First setup of the Horizon Client: the look of the in-game menu (theme, menu size, background, blur).
// Shown once after an install (client 0.3.3+) and again from the "Look" button of the game page card.
// The values go into the client's host.json (ui.* keys, Rust: horizonhost.rs look_write); "Later" writes
// nothing, so the game shows its own first-start screen.
import { useEffect, useState } from 'react';
import { Loader2 } from 'lucide-react';
import { backend, type HhLook, type HhLookInfo, type HhWhere } from '../data/backend';
import { useHubState } from '../state';
import { useT } from '../i18n';
import { Modal } from './Modal';
import { Toggle } from './common';
import '../styles-hcsetup.css';

/** The first client with the look keys and the in-game first-start screen. */
export const LOOK_MIN_VERSION = '0.3.3';

/** True when `v` is at least `min`. A version that is not numeric (hand-built test copy) counts as current. */
export function versionAtLeast(v: string | null | undefined, min = LOOK_MIN_VERSION): boolean {
  const nums = (s: string) => (/^v?(\d+(?:\.\d+)*)/.exec(s.trim())?.[1] ?? '').split('.').filter(Boolean).map(Number);
  const a = nums(v ?? '');
  if (a.length === 0) return true;
  const b = nums(min);
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    const d = (a[i] ?? 0) - (b[i] ?? 0);
    if (d !== 0) return d > 0;
  }
  return true;
}

const THEMES = [
  { id: 0, key: 'stadium' },
  { id: 1, key: 'exchange' },
  { id: 2, key: 'classic' },
] as const;

/** Whether the menu is fullscreen with this theme and menu choice (client: stadium = fullscreen, others = window). */
const isFull = (look: HhLook) => (look.menuMode === 0 ? look.theme === 0 : look.menuMode === 1);

/** A small drawing of the menu over the game: theme colours, fullscreen or window, dim level and blur. */
function Preview({ look, theme }: { look: HhLook; theme: number }) {
  return (
    <div className={'hcs-pv t' + theme + (isFull({ ...look, theme }) ? ' full' : ' win') + ' bg' + look.background + (look.blur ? ' blur' : '')} aria-hidden>
      <div className="hcs-scene"><i /><i /><i /></div>
      <div className="hcs-dim" />
      <div className="hcs-menu">
        <div className="hcs-top"><b /><b /><b /></div>
        <div className="hcs-body">
          <div className="hcs-side"><b className="on" /><b /><b /><b /></div>
          <div className="hcs-main"><b /><b /><b /><b /></div>
        </div>
      </div>
    </div>
  );
}

function Seg<T extends number>({ value, options, onChange, label }: { value: T; options: [T, string][]; onChange: (v: T) => void; label: string }) {
  return (
    <div className="seg small-seg hcs-seg" role="radiogroup" aria-label={label}>
      {options.map(([v, text]) => (
        <button key={v} role="radio" aria-checked={value === v} className={value === v ? 'on' : ''} onClick={() => onChange(v)}>{text}</button>
      ))}
    </div>
  );
}

/** `first`: right after the install (button "Later"); otherwise opened from the card (button "Cancel" via the dialog's X, "Later" hidden). */
export function HorizonLook({ where, first, onClose, preset }: { where: HhWhere; first?: boolean; onClose: (saved: boolean) => void; preset?: HhLookInfo | null }) {
  const t = useT();
  const hub = useHubState();
  const h = backend.horizon;
  const [info, setInfo] = useState<HhLookInfo | null>(preset ?? null);
  const [look, setLook] = useState<HhLook | null>(preset?.look ?? null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (preset || !h?.lookGet) return;
    h.lookGet(where).then((i) => { setInfo(i); setLook(i.look); }).catch((e) => { hub.toast({ ok: false, message: String(e) }); onClose(false); });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const save = async () => {
    if (!look || !h?.lookSet) return;
    setBusy(true);
    const r = await h.lookSet(where, look);
    setBusy(false);
    if (r.ok) { hub.toast({ ok: true, message: t('hcs.saved') }); onClose(true); } else hub.toast(r);
  };
  const set = (p: Partial<HhLook>) => setLook((l) => (l ? { ...l, ...p } : l));
  const full = look ? isFull(look) : true;
  const names = { stadium: t('hcs.stadium'), exchange: t('hcs.exchange'), classic: t('hcs.classic') };
  const subs = { stadium: t('hcs.stadiumSub'), exchange: t('hcs.exchangeSub'), classic: t('hcs.classicSub') };

  return (
    <Modal wide title={t('hcs.title')} onClose={() => onClose(false)}
      actions={<>
        <button className="btn ghost" onClick={() => onClose(false)}>{first ? t('hcs.later') : t('common.cancel')}</button>
        <button className="btn primary" disabled={!look || busy || !!info?.running} onClick={save}>{busy ? <Loader2 size={14} className="spin" /> : null} {t('hcs.save')}</button>
      </>}>
      {!look ? <p className="dim small"><Loader2 size={14} className="spin" /> {t('hcs.loading')}</p> : (
        <div className="hcs">
          <p className="dim small hcs-lead">{t('hcs.lead')}</p>
          {info?.running && <p className="small warn">{t('hcs.running')}</p>}
          <div className="hcs-cards" role="radiogroup" aria-label={t('hcs.theme')}>
            {THEMES.map((th) => (
              <button key={th.id} role="radio" aria-checked={look.theme === th.id} className={'hcs-card' + (look.theme === th.id ? ' on' : '')} onClick={() => set({ theme: th.id })}>
                <Preview look={look} theme={th.id} />
                <span className="hcs-name">{names[th.key]}</span>
                <span className="dim small">{subs[th.key]}</span>
              </button>
            ))}
          </div>
          <div className="hcs-opts">
            <div className="hcs-opt"><span>{t('hcs.menu')}</span>
              <Seg label={t('hcs.menu')} value={full ? 1 : 2} options={[[1, t('hcs.full')], [2, t('hcs.window')]]}
                onChange={(v) => set({ menuMode: v === (look.theme === 0 ? 1 : 2) && look.menuMode === 0 ? 0 : v })} />
            </div>
            <div className="hcs-opt"><span>{t('hcs.background')}</span>
              <Seg label={t('hcs.background')} value={look.background} options={[[0, t('hcs.light')], [1, t('hcs.medium')], [2, t('hcs.dark')]]} onChange={(v) => set({ background: v })} />
            </div>
            <div className="hcs-opt"><span>{t('hcs.blur')}</span>
              <Toggle on={look.blur !== 0} label={t('hcs.blur')} onChange={() => set({ blur: look.blur ? 0 : 1 })} />
            </div>
          </div>
        </div>
      )}
    </Modal>
  );
}
