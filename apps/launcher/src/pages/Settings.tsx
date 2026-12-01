import { useEffect, useState } from 'react';
import { CheckCircle2, Download, Globe, Home, ShieldCheck, FolderOpen, FolderPlus, HardDrive, Image as ImageIcon, Info, Languages, LayoutGrid, Link2, List, Loader2, LogOut, MessageSquare, Moon, Orbit, Palette, Rows3, Sparkles, Sun, RefreshCw, Trash2, Wand2, XCircle } from 'lucide-react';
import { setModuleIconSet, useModuleIconSet } from '../ui/moduleIcons';
import { LANGS, tn, tp, useI18n, useT } from '../i18n';
import { invoke } from '@tauri-apps/api/core';
import { ACCENTS, go, loadPref, savePref, useHubState, type Look } from '../state';
import { SectionHead, Toggle } from '../ui/common';
import { ServersSettings } from '../ui/LiveServers';
import { timeAgo } from '../data/model';
import { backend, isNative, type AppInfo } from '../data/backend';
import { hubSource } from '../data/hub';
import { UpdatePanel } from '../ui/Updater';
import { LinuxPanel } from '../ui/LinuxSettings';
import { HubSourceSetting } from '../ui/HubSourceSetting';
import { HubAccountBlock } from '../ui/HubAccount';
import { TmxUploadPanel } from '../ui/TmxUpload';
import { ClientBridgeSettings } from '../ui/ClientBridge';
import { BackupPanel } from '../ui/Backup';
import { GbxAssocSetting } from '../ui/GbxOpen';
import { PagesChooser } from '../ui/PagesChooser';
import { StatsFolders } from '../ui/StatsFolders';

const ISSUES = 'https://github.com/cheatoskar/tm-horizon/issues';

const THEMES: Look['theme'][] = ['dark', 'midnight', 'light'];
/** Game styles set the theme and the accent colour in one click. */
const GAME_STYLES: { id: string; theme: Look['theme']; accent: string }[] = [
  { id: 'stadium', theme: 'dark', accent: 'orange' },
  { id: 'eswc', theme: 'dark', accent: 'blue' },
  { id: 'tm2', theme: 'dark', accent: 'teal' },
];

type SecId = 'look' | 'pages' | 'games' | 'online' | 'backup' | 'advanced';
const SECTIONS: { id: SecId; key: string; icon: typeof Palette }[] = [
  { id: 'look', key: 'settings.appearance', icon: Palette },
  { id: 'pages', key: 'pages.title', icon: LayoutGrid },
  { id: 'games', key: 'settings.folders', icon: FolderOpen },
  { id: 'online', key: 'settings.sec.online', icon: Link2 },
  { id: 'backup', key: 'backup.head', icon: HardDrive },
  { id: 'advanced', key: 'settings.advanced', icon: Info },
];

export function Settings({ focus }: { focus?: string }) {
  const hub = useHubState();
  const s = hub.snapshot;
  const [info, setInfo] = useState<AppInfo | undefined>(() => backend.info?.());
  const refreshInfo = () => setInfo(backend.info?.());
  // A switch that could not be saved says so instead of silently staying where it was.
  const saveSwitch = async (patch: Parameters<NonNullable<typeof backend.saveSettings>>[0]) => {
    try { await backend.saveSettings!(patch); } catch (e) { hub.toast({ ok: false, message: t('settings.saveFailed', { error: String(e) }) }); }
    refreshInfo();
  };
  const [hubUrl, setHubUrl] = useState(info?.settings.hubUrl ?? '');
  const [updateUrl, setUpdateUrl] = useState(info?.settings.updateUrl ?? '');
  const { t, choice, setLang } = useI18n();
  const ds = hub.driveScan;
  const set = info?.settings;
  const protoOk = !!info?.protocolCommand && info.protocolCommand.toLowerCase() === info.protocolExpected.toLowerCase();
  const look = hub.look;
  const iconSet = useModuleIconSet();
  const [sec, setSec] = useState<SecId>(() => (focus === 'tmx-upload' ? 'online' : (loadPref('tmhub.setSec') as SecId) || 'look'));
  const pick = (id: SecId) => { setSec(id); savePref('tmhub.setSec', id); };
  // Linked from the Maps page and the Horizon Client card: jump to the TMX upload block.
  useEffect(() => {
    if (focus === 'tmx-upload') { setSec('online'); setTimeout(() => document.getElementById('set-tmx-upload')?.scrollIntoView({ block: 'start' }), 50); }
  }, [focus]);

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>{t('nav.settings')}</h1>
          <span className="dim">{isNative ? t('settings.nativeSub', { v: info?.version, platform: ({ windows: 'Windows', linux: 'Linux', macos: 'macOS' } as Record<string, string>)[info?.platform ?? ''] ?? info?.platform }) : t('settings.previewSub')}</span>
        </div>
        <div className="grow" />
      </div>

      <div className="set-layout">
      <nav className="set-nav" aria-label={t('nav.settings')}>
        {SECTIONS.map((x) => (
          <button key={x.id} className={'set-nav-item' + (sec === x.id ? ' on' : '')} aria-current={sec === x.id ? 'page' : undefined} onClick={() => pick(x.id)}>
            <x.icon size={16} />{t(x.key)}
          </button>
        ))}
      </nav>
      <div className="settings-wrap">
        {sec === 'look' && <>
        <div className="settings-block">
          <SectionHead hd title={t('settings.appearance')} />
          <section className="panel">
            <div className="setrow">
              {look.theme === 'light' ? <Sun size={18} /> : <Moon size={18} />}
              <div className="grow"><b title={t('settings.themeNote')}>{t('settings.theme')}</b></div>
              <div className="set-ctl presets" role="radiogroup" aria-label={t('settings.theme')}>
                {THEMES.map((th) => (
                  <button key={th} role="radio" aria-checked={look.theme === th} className={'preset' + (look.theme === th ? ' on' : '')} onClick={() => hub.setLook({ theme: th })}>
                    <span className={'dot ' + th} />{t('settings.theme.' + th)}
                  </button>
                ))}
              </div>
            </div>
            <div className="setrow">
              <Sparkles size={18} />
              <div className="grow"><b title={t('settings.stylesNote')}>{t('settings.styles')}</b></div>
              <div className="set-ctl presets" role="radiogroup" aria-label={t('settings.styles')}>
                {GAME_STYLES.map((p) => {
                  const on = look.theme === p.theme && look.accent === p.accent;
                  return (
                    <button key={p.id} role="radio" aria-checked={on} className={'preset' + (on ? ' on' : '')} onClick={() => hub.setLook({ theme: p.theme, accent: p.accent })}>
                      <span className={'dot ' + p.id} />{t('settings.style.' + p.id)}
                    </button>
                  );
                })}
              </div>
            </div>
            <div className="setrow">
              <Palette size={18} />
              <div className="grow"><b title={t('settings.accentNote')}>{t('settings.accent')}</b></div>
              <div className="set-ctl swatches" role="radiogroup" aria-label={t('settings.accent')}>
                {ACCENTS.filter((a) => a !== 'teal').map((a) => (
                  <button key={a} role="radio" aria-checked={look.accent === a} className={'swatch sw-' + a + (look.accent === a ? ' on' : '')}
                    title={t('accent.' + a)} aria-label={t('accent.' + a)} onClick={() => hub.setLook({ accent: a })} />
                ))}
              </div>
            </div>
            <div className="setrow">
              <Rows3 size={18} />
              <div className="grow"><b title={t('settings.compactNote')}>{t('settings.compact')}</b></div>
              <div className="set-ctl"><Toggle on={look.density === 'compact'} label={t('settings.compact')} onChange={() => hub.setLook({ density: look.density === 'compact' ? 'normal' : 'compact' })} /></div>
            </div>
            <ImgCacheRow />
            <div className="setrow">
              <Orbit size={18} />
              <div className="grow"><b title={t('settings.moduleIconsNote')}>{t('settings.moduleIcons')}</b></div>
              <div className="set-ctl"><div className="seg small-seg" role="radiogroup" aria-label={t('settings.moduleIcons')}>
                {(['distinct', 'saturn'] as const).map((k) => <button key={k} role="radio" aria-checked={iconSet === k} className={iconSet === k ? 'on' : ''} onClick={() => setModuleIconSet(k)}>{t('settings.moduleIcons.' + k)}</button>)}
              </div></div>
            </div>
            <div className="setrow">
              <LayoutGrid size={18} />
              <div className="grow"><b title={t('settings.modsViewNote')}>{t('settings.modsView')}</b></div>
              <div className="set-ctl presets" role="radiogroup" aria-label={t('settings.modsView')}>
                {(['tiles', 'list'] as const).map((v) => (
                  <button key={v} role="radio" aria-checked={look.modsView === v} className={'preset' + (look.modsView === v ? ' on' : '')} onClick={() => hub.setLook({ modsView: v })}>
                    {v === 'tiles' ? <LayoutGrid size={14} /> : <List size={14} />}{t(v === 'tiles' ? 'mods.layoutTiles' : 'mods.layoutList')}
                  </button>
                ))}
              </div>
            </div>
          </section>
        </div>

        <div className="settings-block">
          <SectionHead hd title={t('settings.languageTitle')} />
          <section className="panel">
            <div className="setrow">
              <Languages size={18} />
              <div className="grow"><b title={t('settings.languageNote')}>{t('settings.languageLabel')}</b></div>
              <div className="set-ctl"><select className="text-in" value={choice} onChange={(e) => setLang(e.target.value)} aria-label={t('settings.languageLabel')}>
                <option value="">{t('settings.languageSystem')}</option>
                {LANGS.map((l) => <option key={l.id} value={l.id}>{l.label}</option>)}
              </select></div>
            </div>
          </section>
        </div>
        </>}

        {sec === 'pages' && <>
        <div className="settings-block">
          <SectionHead hd title={t('pages.title')} />
          <section className="panel">
            <PagesChooser />
          </section>
        </div>
        <div className="settings-block">
          <SectionHead hd title={t('nav.home')} />
          <HomeStart />
        </div>
        </>}

        {sec === 'games' && <>
        {isNative && (
          <div className="settings-block">
            <SectionHead hd title={t('wiz.title')} />
            <section className="panel">
              <div className="setrow">
                <Wand2 size={18} />
                <div className="grow"><b title={t('wiz.settingsNote')}>{t('wiz.title')}</b></div>
                <div className="set-ctl"><button className="btn ghost sm" onClick={() => go('setup')}>{t('wiz.open')}</button></div>
              </div>
            </section>
          </div>
        )}

        <div className="settings-block">
          <SectionHead hd title={t('settings.foldersTitle')} />
          <section className="panel">
            <p className="dim small set-scanned">{t('settings.scanned', { ago: timeAgo(s.scannedAt) })}</p>
            <ul className="setlist">
              {s.steamLibraries.map((l) => (
                <li key={l.path}><span className="mono ellip" title={l.path}>{l.path}</span><span className="dim small">Steam · {l.exists ? tp('settings.games', l.appCount) : t('settings.missing')}</span></li>
              ))}
              <li><span className="mono">Ubisoft Connect</span><span className="dim small">{s.games.tm2020.installs.some((i) => i.source === 'Ubisoft Connect') ? 'Trackmania' : t('settings.nothing')}</span></li>
              <li><span className="mono">Epic Games</span><span className="dim small">{s.epic.length ? tp('settings.games', s.epic.length) : t('settings.nothing')}</span></li>
              {set?.extraFolders.map((f) => (
                <li key={f}><span className="mono ellip" title={f}>{f}</span><span className="dim small">{t('settings.added')}</span>
                  <button className="btn icon tiny" title={t('common.remove')} onClick={async () => { await backend.removeFolder!(f); refreshInfo(); }}><Trash2 size={13} /></button></li>
              ))}
              {set?.foundInstalls.map((f) => (
                <li key={f.path + f.game}><span className="mono ellip" title={f.path}>{f.path}</span><span className="dim small">{t('settings.found', { game: hub.game(f.game)?.short ?? f.game })}</span></li>
              ))}
            </ul>
            {isNative && (
              <div className="row-btns">
                <button className="btn ghost sm" title={t('library.scanTip')} onClick={() => backend.rescan().then(() => hub.toast({ message: t('library.scanned') }))}><RefreshCw size={14} /> {t('library.scan')}</button>
                {ds?.running
                  ? <button className="btn ghost sm" onClick={() => backend.cancelDriveScan!()}><XCircle size={14} /> {t('common.stop')}</button>
                  : <button className="btn ghost sm" title={t('library.scanDrivesTip')} onClick={() => backend.scanDrives!().then(() => hub.setDriveScan({ running: true }))}><HardDrive size={14} /> {t('library.scanDrives')}</button>}
                <button className="btn ghost sm" onClick={async () => {
                  const r = await backend.addFolder!();
                  hub.toast({ message: r.added ? t('settings.addedToast', { path: r.path }) : r.message ?? t('settings.nothingAdded'), ok: r.added || !r.message });
                  refreshInfo();
                }}><FolderPlus size={14} /> {t('settings.addFolder')}</button>
              </div>
            )}
            {ds && <p className="dim small ellip">{ds.running ? t('settings.scanning', { n: ds.dirs ?? 0, dir: ds.dir ?? '' }) : ds.result}</p>}
          </section>
        </div>

        {isNative && (
          <div className="settings-block">
            <SectionHead hd title={t('statsdirs.title')} />
            <StatsFolders />
          </div>
        )}

        {isNative && info && (
          <div className="settings-block">
            <SectionHead hd title={t('settings.coversTitle')} />
            <section className="panel">
              <div className="setrow">
                <ImageIcon size={18} />
                <div className="grow">
                  <b title={t('settings.coverDownloadsNote')}>{t('settings.coverDownloads')}</b>
                </div>
                <div className="set-ctl"><Toggle on={set?.coverDownloads !== false} label={t('settings.coverDownloads')}
                  onChange={() => saveSwitch({ coverDownloads: set?.coverDownloads === false })} /></div>
              </div>
            </section>
          </div>
        )}

        </>}

        {sec === 'online' && <>
        {!__RELEASE_PREVIEW__ && <div className="settings-block"><SectionHead hd title="Hub" /><HubSourceSetting /><HubAccountBlock /></div>}
        {isNative && info && (
          <div className="settings-block">
            <SectionHead hd title="Discord" />
            <section className="panel">
              <div className="setrow">
                <MessageSquare size={18} />
                <div className="grow">
                  <b>{t('settings.discordShow')}</b>
                  <div className="dim small setnote">{info.discordAvailable ? t('settings.discordNote') : t('settings.discordSoon')}</div>
                </div>
                {/* Always switchable: with Discord closed it simply has no effect until Discord runs. */}
                <div className="set-ctl"><Toggle on={!!set?.discordPresence} label={t('settings.discordShow')}
                  onChange={() => saveSwitch({ discordPresence: !set?.discordPresence })} /></div>
              </div>
              <div className="setrow">
                <MessageSquare size={18} />
                <div className="grow">
                  <b title={t('settings.discordTasNote')}>{t('settings.discordTas')}</b>
                </div>
                <div className={'set-ctl' + (set?.discordPresence ? '' : ' is-off')}>
                  <Toggle on={set?.discordTas !== false} label={t('settings.discordTas')}
                    onChange={() => saveSwitch({ discordTas: set?.discordTas === false })} />
                </div>
              </div>
            </section>
          </div>
        )}

        <div className="settings-block" id="set-tmx-upload">
          <SectionHead hd title={t('tmxup.title')} />
          <TmxUploadPanel />
        </div>
        <div className="settings-block">
          <SectionHead hd title={t('cb.title')} />
          <section className="panel"><ClientBridgeSettings /></section>
        </div>
        <ServersSettings />

        </>}

        {sec === 'backup' && isNative && (
          <div className="settings-block">
            <SectionHead hd title={t('backup.head')} />
            <BackupPanel />
          </div>
        )}

        {sec === 'advanced' && <>
        <LinuxPanel />

        <div className="settings-block">
          <SectionHead hd title={t('settings.advanced')} />
          <UpdatePanel />
          {isNative && info && (
            <section className="panel">
              <div className="setrow">
                <Link2 size={18} />
                <div className="grow"><b>{t('settings.protoTitle')}</b><div className="dim small setnote">{protoOk ? t('settings.protoOk') : info.protocolCommand ? t('settings.protoOther') : t('settings.protoNone')}</div></div>
                <div className="set-ctl">{protoOk
                  ? <button className="btn ghost sm" onClick={async () => { hub.toast(await backend.protocol!.unregister()); refreshInfo(); }}>{t('common.remove')}</button>
                  : <button className="btn ghost sm" onClick={async () => { hub.toast(await backend.protocol!.register()); refreshInfo(); }}>{t('settings.setUp')}</button>}</div>
              </div>
              <GbxAssocSetting />
              <div className="setrow">
                <LogOut size={18} />
                <div className="grow"><b>{t('settings.embedded')}</b><div className="dim small setnote">{tn('settings.embeddedNote', { dir: <span className="mono">{info.embeddedProfile}</span> })}</div></div>
                <div className="set-ctl"><button className="btn ghost sm" onClick={() => hub.setConfirm({
                  title: t('settings.signOutTitle'), ok: t('settings.signOut'),
                  text: t('settings.signOutText'),
                  onOk: async () => { try { await backend.web!.clear(); hub.toast({ message: t('settings.signedOut') }); } catch (e) { hub.toast({ message: String(e), ok: false }); } },
                })}>{t('settings.signOut')}</button></div>
              </div>
              {!__RELEASE_PREVIEW__ && <>
              <div className="setrow set-url">
                <Globe size={18} />
                <div className="grow"><b>{t('settings.hubUrl')}</b><div className="dim small setnote">{(hubSource === 'remote' ? t('settings.hubRemote') : t('settings.hubBundled')) + ' · ' + t('settings.hubNote')}</div></div>
                <div className="set-ctl">
                  <input className="text-in mono" value={hubUrl} onChange={(e) => setHubUrl(e.target.value)} spellCheck={false} aria-label={t('settings.hubUrl')} />
                  <button className="btn ghost sm" onClick={async () => { await backend.saveSettings!({ hubUrl }); refreshInfo(); hub.toast({ message: t('settings.savedNextStart') }); }}>{t('common.save')}</button>
                </div>
              </div>
              <div className="setrow set-url">
                <Download size={18} />
                <div className="grow"><b title={t('settings.updateUrlNote')}>{t('settings.updateUrl')}</b></div>
                <div className="set-ctl">
                  <input className="text-in mono" value={updateUrl} onChange={(e) => setUpdateUrl(e.target.value)} spellCheck={false} aria-label={t('settings.updateUrl')} />
                  <button className="btn ghost sm" onClick={async () => { await backend.saveSettings!({ updateUrl }); refreshInfo(); hub.toast({ message: t('settings.savedNextStart') }); }}>{t('common.save')}</button>
                </div>
              </div>
              </>}
              <div className="setrow">
                <FolderOpen size={18} />
                <div className="grow"><b>{t('settings.appData')}</b><div className="dim small setnote mono ellip" title={info.dataDir}>{info.dataDir}</div></div>
                <div className="set-ctl"><button className="btn ghost sm" onClick={() => backend.reveal!(info.dataDir)}>{t('common.open')}</button></div>
              </div>
            </section>
          )}
          <section className="panel">
            <SectionHead hd title={t('settings.sources')} sub={t('settings.sourcesSub')} right={isNative && <button className="btn ghost sm" title={t('settings.refreshSources')} onClick={() => backend.refreshIndex!()}><RefreshCw size={14} /></button>} />
            <ul className="setlist">
              {hub.index.servers.map((x) => (
                <li key={x.server}>
                  <span className="mono ellip" title={x.server}>{x.server}</span>
                  {x.ok ? <span className="small good"><CheckCircle2 size={13} /> {x.count}</span> : <span className="small warn" title={x.error}><XCircle size={13} /> {t('settings.failed')}</span>}
                </li>
              ))}
            </ul>
            <p className="dim small">{t('settings.checked', { ago: timeAgo(hub.index.fetchedAt) })}</p>
          </section>
          {/* About / credits: licence and where the official game covers come from. */}
          <section className="panel">
            <SectionHead hd title={t('settings.about')} />
            <div className="setrow">
              <Info size={18} />
              <div className="grow small">
                <div>TM Horizon Launcher {info?.version ?? ''} · {t('settings.aboutLicence')}</div>
                <div className="dim">{t('settings.coverCredit')}</div>
              </div>
            </div>
            {__RELEASE_PREVIEW__ && (
              <div className="setrow">
                <ShieldCheck size={18} />
                <div className="grow small">
                  <b>{t('about.privacyTitle')}</b>
                  <div className="dim setnote">{t('about.privacy')}</div>
                  <div className="dim setnote">{t('about.privacyHosts')}</div>
                </div>
              </div>
            )}
            <div className="setrow">
              <MessageSquare size={18} />
              <div className="grow small">
                <div className="dim">{t('about.trademark')}</div>
                <div className="dim">{t('about.contact')} <button className="linkish small" onClick={() => backend.openExternal(ISSUES)}>{ISSUES.replace('https://', '')}</button></div>
              </div>
            </div>
          </section>
        </div>
        </>}
      </div>
      </div>
    </div>
  );
}

/** Which game Home shows at start. (Play on Home always starts the game; its chevron shows the profile first.) */
function HomeStart() {
  const hub = useHubState();
  const { t } = useI18n();
  const info = backend.info?.().settings;
  const [def, setDef] = useState(() => info?.defaultGame ?? loadPref('tmhub.defaultGame'));
  const save = async (patch: { defaultGame?: string }) => {
    if (backend.saveSettings) await backend.saveSettings(patch);
    if (patch.defaultGame !== undefined) savePref('tmhub.defaultGame', patch.defaultGame);
  };
  return (
    <section className="panel">
      <div className="setrow">
        <Home size={18} />
        <div className="grow"><b title={t('settings.defaultGameNote')}>{t('settings.defaultGame')}</b></div>
        <div className="set-ctl">
          <select className="text-in" value={def} onChange={(e) => { setDef(e.target.value); save({ defaultGame: e.target.value }); }}>
            <option value="">{t('settings.defaultGameAuto')}</option>
            {hub.games.filter((g) => g.installed).map((g) => <option key={g.id} value={g.id}>{g.name}</option>)}
          </select>
        </div>
      </div>
    </section>
  );
}

/** Picture cache (covers, thumbnails, site icons): size and a button to empty it. */
function ImgCacheRow() {
  const t = useT();
  const [info, setInfo] = useState<{ bytes: number; files: number; max: number } | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => { if (isNative) invoke<{ bytes: number; files: number; max: number }>('img_cache_info').then(setInfo).catch(() => setInfo(null)); }, []);
  if (!isNative) return null;
  const mb = (b: number) => `${(b / 1048576).toFixed(b < 10485760 ? 1 : 0)} MB`;
  return (
    <div className="setrow">
      <ImageIcon size={18} />
      <div className="grow"><b>{t('settings.imgCache')}</b><div className="dim small setnote">{info ? t('settings.imgCacheNote', { size: mb(info.bytes), n: info.files, max: mb(info.max) }) : '…'}</div></div>
      <div className="set-ctl">
        <button className="btn ghost sm" disabled={busy || !info?.files} onClick={async () => { setBusy(true); try { setInfo(await invoke('img_cache_clear')); } finally { setBusy(false); } }}>
          {busy ? <Loader2 size={14} className="spin" /> : <Trash2 size={14} />} {t('settings.imgCacheClear')}
        </button>
      </div>
    </div>
  );
}
