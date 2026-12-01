// Horizon Client first setup (menu look): screenshots of the step after an install and of the Look button, with a
// fake native backend (no Tauri, nothing written). Needs the vite preview on port 4174 (or HUB_URL).
//   LANG_UI=de THEME=light node tools/shoot-hcsetup.mjs [outDir]
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

const require = createRequire(path.join(os.homedir(), 'tools', 'playwright', 'package.json'));
const { chromium } = require('playwright');
const here = path.dirname(fileURLToPath(import.meta.url));
const out = process.argv[2] || path.join(here, '..', '..', '..', 'screens', 'launcher-hc-setup');
fs.mkdirSync(out, { recursive: true });
const BASE = process.env.HUB_URL || 'http://localhost:4174/';
const snapshot = JSON.parse(fs.readFileSync(path.join(here, '..', 'src', 'generated', 'snapshot.json'), 'utf8'));
const lang = process.env.LANG_UI || 'en';
// An Original install for the small card (Cpu/Gpu synchro only).
snapshot.games['tm-original'] = { ...(snapshot.games['tm-original'] ?? {}), installs: [{ source: 'Online Patch v2', path: 'C:\\Games\\TMO', exe: 'C:\\Games\\TMO\\TmOriginal.exe' }] };

const base = {
  app_info: {
    version: '0.5.2', platform: 'windows', tmloaderRoot: null, tmloaderDefault: null, embeddedProfile: 'C:\\x', clipsDir: null, dataDir: 'C:\\x', protocolCommand: null, protocolExpected: 'x', pendingLinks: [], pendingFiles: [], discordAvailable: true,
    settings: { hubUrl: '', updateUrl: '', tmloaderDir: null, eswcUseLauncher: false, useLauncher: { tmuf: true }, protocolAsked: true, extraFolders: [], foundInstalls: [], installerHashes: {}, discordAppId: '', discordPresence: true, discordTas: true, coverDownloads: false, language: lang, theme: process.env.THEME || 'dark', accent: 'orange', density: 'normal', modsView: 'tiles', defaultGame: '', playFromHome: false, tickExe: null, updateChannel: 'stable', updateAtStart: false, selectedInstall: {}, linux: {}, setupDone: true, consoles: {}, suggestionsDismissed: [] },
  },
  cached_snapshot: snapshot, scan: snapshot, tml_snapshot: snapshot,
  playtime_all: { games: { tmuf: { seconds: 0, sessions: 0, lastPlayed: 0 } } },
  op_catalog: [], op_installed: { openplanet: false, dir: null, plugins: [] }, more_projects: [],
  gbx_assoc_status: { on: false, current: null, userChoice: null, userChoiceOurs: false }, take_pending_files: [],
  client_bridge_status: { port: null, paired: [], asks: [] }, suggestions_done: [],
  horizon_targets: [], instances_list: [], list_instances: [],
  optimize_state: { supported: true, reason: null, exe: 'C:\\Program Files (x86)\\TmUnitedForever\\TmForever.exe', fso: true, dpi: false, gpu: true, canUndo: true },
  syscfg_state: { path: 'C:\\Users\\me\\Documents\\TrackMania\\Config\\Default.SystemConfig.Gbx', display: { format: 'binary', width: 2560, height: 1440, windowPreset: 0, colorDepth: 1, antialiasing: 5, refresh: 0, vsync: true, fullscreen: false, textures: 3, shadows: 5 }, writable: true, tips: ['vsync', 'aa'], canUndo: false },
  dxvk_state: { supported: true, reason: null, dir: 'C:\\Program Files (x86)\\TmUnitedForever', status: 'off', version: '3.1.1', admin: true },
  gpusync_state: { supported: true, value: 7, writable: true, path: 'C:\\Users\\me\\Documents\\TrackMania\\Config\\Default.SystemConfig.Gbx', canUndo: false, reason: null },
  horizon_tml_status: { tmloader: true, installed: ['0.3.1'], source: { kind: 'github' }, update: false, profilesOn: [], profiles: [], plugins: [], hostRoot: null, hasLog: false },
  startwatch_state: { supported: true, on: false, rows: [] },
  bench_state: { available: true, dir: 'C:\\x', lastMap: 'C:\\Users\\me\\Documents\\TrackMania\\Tracks\\Challenges\\A01-Race.Challenge.Gbx', results: [{ file: 'a', label: 'baseline', run: 1, avgFps: 212.4, low1Fps: 140.2, low01Fps: 98.1, stutters: 2 }], compare: [] },
  replay_state: { replaysDir: 'C:\\x', archiveDir: 'C:\\Users\\me\\Documents\\TM Horizon\\Replay-Archiv\\tmuf', count: 12043, bytes: 2.1e9, archivedCount: 0, archivedBytes: 0, days: 60, keep: 300, canUndo: false },
};


const theme = process.env.THEME || 'dark';
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 1 });
await page.addInitScript(({ fx }) => {
  let n = 1;
  const st = { inst: null, look: { look: { theme: 0, menuMode: 0, background: 1, blur: 1 }, configured: false, welcomeDone: false, shared: true, path: 'C:\Users\me\AppData\Roaming\Horizon Client\shared\host.json', running: false } };
  window.__st = st;
  const status = () => ({ game: 'tmn-eswc', dir: 'C:\Games\ESWC', hostRoot: 'C:\Games\ESWC\horizon', installed: st.inst, loader: st.inst ? 'horizon' : 'none', loaderOwner: null, exe: { known: 'ESWC 2008', name: 'TmNationsESWC.exe', sha256: 'a'.repeat(64) }, source: { kind: 'github', version: '0.3.3', path: 'github.com/x' }, update: false, previous: null, previousOwner: null, chained: null, customPlugins: false, runtimeModules: true, autosavePresent: false, autosaveMigrated: false, plugins: [], backups: [], hasLog: false });
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
    transformCallback: () => n++, convertFileSrc: (p) => p,
    invoke: async (cmd, args) => {
      if (cmd.startsWith('plugin:')) return n++;
      if (cmd === 'cached_image') return args.url;
      if (cmd === 'horizon_targets') return [{ dir: 'C:\Games\ESWC', label: 'ESWC', kind: 'install', instanceId: null, hostInstalled: st.inst }];
      if (cmd === 'horizon_status') return status();
      if (cmd === 'horizon_prepare') return { game: 'tmn-eswc', dir: 'C:\Games\ESWC', version: '0.3.3', installed: null, files: [], chains: null, autosavePresent: false, exeKnown: 'ESWC', warnings: [], backupRoot: 'x' };
      if (cmd === 'horizon_apply') { st.inst = '0.3.3'; return { ok: true, message: 'Installed' }; }
      if (cmd === 'horizon_look_get') return st.look;
      if (cmd === 'horizon_look_set') { st.look = { ...st.look, look: args.look, configured: true }; return { ok: true, message: 'saved' }; }
      if (cmd in fx) return fx[cmd];
      if (/(^list|_list)$/.test(cmd)) return [];
      return null;
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
}, { fx: base });
const errors = [];
page.on('pageerror', (e) => errors.push(String(e)));
await page.goto(BASE + '#/game/tmn-eswc', { waitUntil: 'load' });
await page.waitForTimeout(2500);
const shot = async (name) => { await page.waitForTimeout(500); await page.screenshot({ path: path.join(out, `${name}-${theme}-${lang}.png`) }); console.log('saved', name); };
// The card opens on click of the row; the switch installs (file list first).
await page.locator('.hh-card .hh-row').first().scrollIntoViewIfNeeded();
await page.locator('.hh-card .toggle').first().click();
await page.waitForTimeout(800);
await page.locator('.modal-actions .btn.primary').first().click();
await page.waitForTimeout(1500);
await shot('1-first-setup');
// Pick Exchange + window + dark, no blur, as a second view.
await page.locator('.hcs-card').nth(1).click();
await page.locator('.hcs-seg button').nth(1).click(); // Window
await page.locator('.hcs-seg button').nth(4).click(); // Dark
await page.locator('.hcs-opt .toggle').click();
await shot('2-exchange-dark-noblur');
await page.locator('.modal-actions .btn.primary').first().click();
await page.waitForTimeout(800);
console.log('saved look', JSON.stringify(await page.evaluate(() => window.__st.look.look)));
await page.locator('.hh-card .hh-row .btn', { hasText: /Look|Aussehen/ }).first().click();
await page.waitForTimeout(800);
await shot('3-look-button-prefilled');
console.log(errors.length ? 'errors: ' + errors.slice(0, 3).join(' | ') : 'no page errors');
await browser.close();
