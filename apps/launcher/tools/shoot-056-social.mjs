// 0.5.6 look rework: full-page screenshots of every page and the game page tabs, with a
// fake native backend (no Tauri, nothing written). Needs the vite preview on port 4174 (or HUB_URL).
//   node tools/shoot-053.mjs [outDir] [suffix] [filter...]
// Prints the height of the main column and of the side column, so the balance can be compared before/after.
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

const require = createRequire(path.join(os.homedir(), 'tools', 'playwright', 'package.json'));
const { chromium } = require('playwright');
const here = path.dirname(fileURLToPath(import.meta.url));
const out = process.argv[2] || path.join(here, '..', '..', '..', 'screens', '056');
fs.mkdirSync(out, { recursive: true });
const BASE = process.env.HUB_URL || 'http://localhost:4174/';
const snapshot = JSON.parse(fs.readFileSync(path.join(here, '..', 'src', 'generated', 'snapshot.json'), 'utf8'));
const lang = process.env.LANG_UI || 'en';
// An Original install for the small card (Cpu/Gpu synchro only).
snapshot.games['tm-original'] = { ...(snapshot.games['tm-original'] ?? {}), installs: [{ source: 'Online Patch v2', path: 'C:\\Games\\TMO', exe: 'C:\\Games\\TMO\\TmOriginal.exe' }] };

const QI = (name, mode, players, max, map) => ({ gameTag: 1, reportedAddress: '', hostLogin: name.toLowerCase().replace(/\W/g, ''), password: false, spectatorPassword: false, players, maxPlayers: max, spectators: 0, maxSpectators: 8, ladderMode: 0, nameRaw: name, name, commentRaw: '', comment: '', packMask: null, playerList: [], modeId: 1, mode, limit: 300000, limitKind: 'ms', nbMaps: 1, maps: [{ nameRaw: map, name: map, goldMs: 0, copper: 0, environment: 'Stadium', mood: 'Day' }] });
const REG = [['tmnf', '81.2.3.4:2350', 'Nations Race Hub'], ['tmnf', '82.2.3.4:2350', 'TMNF Cup Online'], ['tmuf', '83.2.3.4:2350', 'United Fun Server'], ['tmuf', '84.2.3.4:2350', 'RPG Beginner Island'], ['eswc', '85.2.3.4:2350', 'ESWC Practice']];
const REGISTRY = { enabled: true, servers: REG.map(([game, address, name]) => ({ game, address, name, source: 'seed' })) };
const QROWS = REG.map(([game, address, name], i) => ({ game, address, state: i === 4 ? 'offline' : 'ok', info: i === 4 ? null : QI(name, ['Race', 'Cup', 'Rounds', 'Team'][i % 4], 4 + i * 7, 32, 'A0' + (i + 1) + '-Race'), pingMs: 30 + i * 9, checkedAt: Date.now() - 20000, error: null, errorText: null, cached: false, pausedUntil: 0 }));
const KIND = (id, label) => ({ id, label, status: 'built', package: null, mapExt: '.Challenge.Gbx', loginForLan: false, loginForInternet: true, loginPage: null, query: null, tmx: null, engines: [], matchStyle: 'legacy', cfgStyle: 'x', reason: '' });
const SDEF = (id, game, name, internet) => ({ id, game, engine: 'x', name, comment: '', password: '', specPassword: '', maxPlayers: 32, maxSpectators: 8, internet, ports: { game: 2350, p2p: 3450, xmlrpc: 5000 }, maps: [], match: { mode: 'Cup', timeLimitS: 300, pointsLimit: 100, rounds: 5, laps: 0, chatTimeS: 10, randomOrder: false, newRules: false }, guests: [], blacklist: [], admins: [], serverLogin: '', validationKey: '', randomizer: { preset: '', autoSkip: '', timeLimitMin: 0, webPort: 0 }, upnp: false, autostart: false, listing: { consentAt: null, hubId: null, address: null, hasToken: false }, created: '2026-11-01' });
const HOST = { kinds: [KIND('tmnf', 'Nations Forever'), KIND('tmuf', 'United Forever')], randomizerRepo: '', platform: 'windows', servers: [
  { def: SDEF('a', 'tmnf', 'Friday Cup', true), run: { state: 'running', step: null, error: null, started: Date.now() - 600000, upnp: null }, leftover: false, hasAccount: true, hasToken: false },
  { def: SDEF('b', 'tmuf', 'LAN Evening', false), run: { state: 'stopped', step: null, error: null, started: null, upnp: null }, leftover: false, hasAccount: true, hasToken: false } ] };
const base = {
  host_overview: HOST,
  mod_installs: [{ entryId: 'mod-always-official', game: 'tmuf', kind: 'file', source: 'github', version: '1.2.0', asset: 'a.zip', sha256: 'x', files: [], root: 'C://x', installedAt: '2026-11-01', backupId: null, autoUpdate: true }, { entryId: 'mod-twinkie', game: 'tmnf', kind: 'file', source: 'github', version: '2.0.2', asset: 'a.zip', sha256: 'x', files: [], root: 'C://x', installedAt: '2026-11-02', backupId: null, autoUpdate: false }],
  mod_updates_check: [{ entryId: 'mod-twinkie', game: 'tmnf', installed: '2.0.2', latest: '2.1.0', update: true, autoUpdate: false, error: null }],
  horizon_updates: [], catalog_mod_backups: [],
  server_registry: REGISTRY, server_status_cached: QROWS, server_status_all: QROWS,
  tmx_upload_status: { games: [{ game: 'tmnf', site: 'tmnf.exchange', enabled: true, source: 'mod', folder: null }, { game: 'tmuf', site: 'tmnf.exchange', enabled: false, source: 'folder', folder: null }], confirmed: true, bridge: { state: 'no-game', mod: null }, handoverPort: null, signin: [], queue: [], history: [] },
  img_cache_info: { bytes: 31457280, files: 212, max: 524288000 },
  app_info: {
    version: '0.5.2', platform: 'windows', tmloaderRoot: null, tmloaderDefault: null, embeddedProfile: 'C:\\x', clipsDir: null, dataDir: 'C:\\x', protocolCommand: null, protocolExpected: 'x', pendingLinks: [], pendingFiles: [], discordAvailable: true,
    settings: { hubUrl: '', updateUrl: '', tmloaderDir: null, eswcUseLauncher: false, useLauncher: { tmuf: true }, protocolAsked: true, extraFolders: [], foundInstalls: [], installerHashes: {}, discordAppId: '', discordPresence: true, discordTas: true, coverDownloads: false, language: lang, theme: 'dark', accent: 'orange', density: 'normal', modsView: 'tiles', defaultGame: '', playFromHome: false, tickExe: null, updateChannel: 'stable', updateAtStart: false, selectedInstall: {}, linux: {}, setupDone: true, consoles: {}, suggestionsDismissed: [] },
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

async function shoot(name, hash, { width = 1440, fx = {}, sel = null, clipAbove = 0, click = [] } = {}) {
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width, height: 900 }, deviceScaleFactor: 1 });
  await page.addInitScript(({ fx }) => {
    let n = 1;
    window.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
      transformCallback: () => n++,
      convertFileSrc: (p) => p,
      invoke: async (cmd, args) => {
        if (cmd.startsWith('plugin:')) return n++;
        if (cmd === 'cached_image') return args.url;
        if (cmd in fx) return fx[cmd];
        if (/(^list|_list)$/.test(cmd)) return [];
        return null;
      },
    };
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  }, { fx: { ...base, ...fx } });
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(BASE + hash, { waitUntil: 'load' });
  await page.waitForTimeout(2500);
  for (const c of click) { await page.locator(c).first().click(); await page.waitForTimeout(700); }
  const cols = await page.evaluate(() => {
    const h = (s) => { const e = document.querySelector(s); return e ? Math.round(e.getBoundingClientRect().height) : null; };
    // The page scrolls inside .main (the window itself does not grow).
    return { main: h('.game-grid > .col:not(.side)') ?? h('.home-grid > .home-col'), side: h('.game-grid > .col.side') ?? h('.home-grid > .home-news') };
  });
  if (process.env.PROBE) console.log(await page.evaluate((sel) => [...document.querySelectorAll(sel)].map((e) => { const r = e.getBoundingClientRect(); return `${e.tagName}.${e.className} x=${Math.round(r.x)} y=${Math.round(r.y)} w=${Math.round(r.width)} h=${Math.round(r.height)}`; }).join(' | '), process.env.PROBE));
  // Full page: let the scroll box grow to its content for the shot.
  await page.addStyleTag({ content: 'html, body, #root, .app, .main, .content { height: auto !important; max-height: none !important; overflow: visible !important; }' });
  await page.waitForTimeout(300);
  const target = sel ? page.locator(sel).first() : null;
  if (clipAbove && target && await target.count()) {
    // The element plus `clipAbove` px above it (the gap between the server table and the Events head).
    const b = await target.boundingBox();
    await page.screenshot({ path: path.join(out, name + '.png'), fullPage: true, clip: { x: 0, y: Math.max(0, b.y - clipAbove), width, height: b.height + clipAbove } });
  } else if (target && await target.count()) await target.screenshot({ path: path.join(out, name + '.png') });
  else if (process.env.CROP) await page.screenshot({ path: path.join(out, name + '.png'), fullPage: true, clip: { x: 0, y: 0, width, height: Number(process.env.CROP) } });
  else await page.screenshot({ path: path.join(out, name + '.png'), fullPage: true });
  console.log('saved', name, `main=${cols.main} side=${cols.side}`, errors.length ? 'errors: ' + errors.slice(0, 2).join(' | ') : '');
  await browser.close();
}

const sfx = process.argv[3] || 'now';
const only = process.argv.slice(4);
const run = (n) => !only.length || only.some((o) => n.includes(o));
const nav = (label) => ({ click: [`.set-nav-item:has-text("${label}")`] });
const W = { width: 1920 };
const shots = [
  ['servers', '#/servers', {  }],
  ['servers-1920', '#/servers', { width: 1920 }],
  ['servers-events', '#/servers', { click: ['.gp-tab:has-text("Events")'] }],
  ['servers-events-1920', '#/servers', { click: ['.gp-tab:has-text("Events")'], width: 1920 }],
  ['servers-own', '#/servers/host', {  }],
  ['servers-own-1920', '#/servers/host', { width: 1920 }],
  ['mods', '#/mods', {  }],
  ['mods-1920', '#/mods', { width: 1920 }],
  ['mods-list', '#/mods', { click: ['.layout-seg button:has-text("List")'] }],
  ['mods-list-1920', '#/mods', { click: ['.layout-seg button:has-text("List")'], width: 1920 }],
  ['mods-installed', '#/mods', { click: ['.seg button:has-text("Installed")'] }],
  ['mods-installed-1920', '#/mods', { click: ['.seg button:has-text("Installed")'], width: 1920 }],
  ['moddetail', '#/mods/TM%20Vibrant%20Shaders', {  }],
  ['moddetail-1920', '#/mods/TM%20Vibrant%20Shaders', { width: 1920 }],
  ['settings-online', '#/settings', { click: ['.set-nav-item:has-text("Online")'] }],
  ['settings-online-1920', '#/settings', { click: ['.set-nav-item:has-text("Online")'], width: 1920 }],
  ['settings-advanced', '#/settings', { click: ['.set-nav-item:has-text("Advanced")'] }],
  ['settings-advanced-1920', '#/settings', { click: ['.set-nav-item:has-text("Advanced")'], width: 1920 }],
  ['settings-backup', '#/settings', { click: ['.set-nav-item:has-text("Backup")'] }],
  ['settings-backup-1920', '#/settings', { click: ['.set-nav-item:has-text("Backup")'], width: 1920 }],
];
for (const [n, h, o] of shots) if (run(n)) await shoot(`${n}-${sfx}`, h, o);
