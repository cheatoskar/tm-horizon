// 0.5.6 pages polish: Stats, Profiles, Library and Home at 1440 and 1920 px, with a
// fake native backend (no Tauri, nothing written). Needs the vite preview on port 4174 (or HUB_URL).
//   HUB_URL=http://localhost:4176/ node tools/shoot-056-pages.mjs [outDir] [suffix] [filter...]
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

const base = {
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

// Stats: several games, 260 days of play, maps with runs.
const day = (n) => new Date(Date.now() - n * 86400000).toISOString().slice(0, 10);
const rnd = (a) => { let s = a; return () => (s = (s * 16807) % 2147483647) / 2147483647; };
const r1 = rnd(7);
const statsDays = [];
for (let i = 0; i < 260; i++) for (const [fam, p] of [['forever', 0.55], ['maniaplanet', 0.25], ['tm2020', 0.15]]) if (r1() < p) statsDays.push({ day: day(i), family: fam, seconds: Math.round(600 + r1() * 7000) });
const mapNames = ['A01-Race', '$o$f90Dirt Devil', 'Sunset Run', '$00fBlue Lagoon', 'Canyon Sprint', 'Stadium Cup #4', 'Hyper Loop', 'Night Drive', 'Pro A-4', 'E07-Endurance'];
const statsMaps = [];
for (const [fi, fam] of ['forever', 'maniaplanet', 'tm2020'].entries()) for (let i = 0; i < 14; i++) statsMaps.push({ family: fam, uid: fam + i, name: mapNames[(i + fi) % mapNames.length] + (i > 9 ? ' ' + i : ''), env: ['Stadium', 'Canyon', 'Rally', 'Island'][i % 4], runs: Math.round(300 / (i + 1) + r1() * 20), bestMs: 38000 + Math.round(r1() * 40000), bestRespawns: i % 3, bestAt: Date.now() - i * 5e8, lastAt: Date.now() - i * 4e8, finishes: null, starts: null, respawns: null, hostBestMs: null, cleanRuns: 5, cleanBestMs: 41000, campaign: i < 3 });
const timeline = [];
for (let i = 0; i < 12; i++) for (const fam of ['forever', 'maniaplanet']) timeline.push({ month: new Date(Date.UTC(new Date().getUTCFullYear(), new Date().getUTCMonth() - i, 1)).toISOString().slice(0, 7), family: fam, runs: Math.round(r1() * 90), pbs: Math.round(r1() * 12) });
const runDays = statsDays.map((d) => ({ day: d.day, family: d.family, runs: Math.round(d.seconds / 300), pbs: r1() < 0.1 ? 1 : 0 }));
const statsFx = {
  stats_tmx: [], stats_map_thumb: null,
  stats_report: {
    games: [
      { family: 'forever', seconds: { tmnf: 3600 * 140, tmuf: 3600 * 30 }, sessions: 412, lastPlayed: Date.now(), maps: 140, runs: 9120, finishes: null, respawns: null, folders: [], hostEvents: false, profiles: [{ name: 'osaro', seconds: 3600 * 300 }], profileSeconds: 3600 * 300, beforeSeconds: 3600 * 130 },
      { family: 'maniaplanet', seconds: { 'tm2-stadium': 3600 * 44, 'tm2-canyon': 3600 * 6 }, sessions: 90, lastPlayed: Date.now(), maps: 51, runs: 1840, finishes: null, respawns: null, folders: [], hostEvents: false },
      { family: 'tm2020', seconds: { tm2020: 3600 * 12 }, sessions: 33, lastPlayed: Date.now(), maps: 22, runs: 600, finishes: null, respawns: null, folders: [], hostEvents: false },
    ],
    maps: statsMaps, days: statsDays, files: 11200, foreign: 3, duplicates: 12, generatedAt: new Date().toISOString(), pending: 0, indexing: false, newFiles: 0, parsedFiles: 0,
    playtimeSince: Date.now() - 200 * 86400000, timeline, runDays, copies: [{ id: 'a', family: 'forever', label: 'TMNF (Steam)', path: 'C:\\x' }, { id: 'b', family: 'forever', label: 'TMUF', path: 'C:\\y' }], copy: null,
  },
};
const playFx = { playtime_all: { games: { tmnf: { seconds: 3600 * 140, sessions: 200, lastPlayed: 0 }, tmuf: { seconds: 3600 * 30, sessions: 40, lastPlayed: 0 }, 'tm2-stadium': { seconds: 3600 * 44, sessions: 90, lastPlayed: 0 } } } };
const homeFx = {
  ...playFx,
  exchange_news: [
    { id: 'p1', game: 'tmnf', host: 'tmnf.exchange', title: 'Events of the month - November', date: day(3) + 'T10:00:00Z', author: 'Admin', teaser: 'Maps of the month and more.', image: null, link: 'https://tmnf.exchange/post/1', event: true, eventDate: null },
    { id: 'p2', game: 'tmnf', host: 'tmnf.exchange', title: 'New site feature: replays', date: day(8) + 'T10:00:00Z', author: 'Admin', teaser: 'You can now upload replays directly.', image: null, link: 'https://tmnf.exchange/post/2' },
    { id: 'p3', game: 'tmuf', host: 'tmuf.exchange', title: 'MTC November 2026 - sign up', date: day(2) + 'T10:00:00Z', author: 'Admin', teaser: 'Sign up now.', image: null, link: 'https://tmuf.exchange/post/3', event: true, eventDate: null },
  ],
};

async function shoot(name, hash,{ width = 1440, fx = {}, sel = null, clipAbove = 0, click = [] } = {}) {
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
  // Full page: let the scroll box grow to its content for the shot.
  await page.addStyleTag({ content: 'html, body, #root, .app, .main, .content { height: auto !important; max-height: none !important; overflow: visible !important; }' });
  await page.waitForTimeout(300);
  const target = sel ? page.locator(sel).first() : null;
  if (clipAbove && target && await target.count()) {
    // The element plus `clipAbove` px above it (the gap between the server table and the Events head).
    const b = await target.boundingBox();
    await page.screenshot({ path: path.join(out, name + '.png'), fullPage: true, clip: { x: 0, y: Math.max(0, b.y - clipAbove), width, height: b.height + clipAbove } });
  } else if (target && await target.count()) await target.screenshot({ path: path.join(out, name + '.png') });
  else await page.screenshot({ path: path.join(out, name + '.png'), fullPage: true });
  const mism = await page.evaluate(() => {
    const sel = '.btn:not(.play), .seg, .select, .fchip, .text-in, .search, input.input';
    const out = [];
    for (const p of document.querySelectorAll('.main *')) {
      const kids = Array.from(p.children).filter((c) => c.matches(sel) && c.getBoundingClientRect().height > 0);
      const nested = Array.from(p.children).flatMap((c) => (c.matches('.row-btns, .chips') ? Array.from(c.children).filter((k) => k.matches(sel)) : []));
      const all = [...kids, ...nested];
      if (all.length < 2) continue;
      const r = all.map((c) => c.getBoundingClientRect());
      const hs = r.map((b) => Math.round(b.height)), cs = r.map((b) => Math.round(b.top + b.height / 2));
      if (new Set(hs).size > 1 || Math.max(...cs) - Math.min(...cs) > 1) out.push((p.className || p.tagName) + ' h=' + hs.join(',') + ' cy=' + cs.join(','));
    }
    return out;
  });
  if (mism.length) console.log('  MISMATCH', mism.join(' || '));
  console.log('saved', name, `main=${cols.main} side=${cols.side}`, errors.length ? 'errors: ' + errors.slice(0, 2).join(' | ') : '');
  await browser.close();
}

const sfx = process.argv[3] || 'now';
const only = process.argv.slice(4);
const run = (n) => !only.length || only.some((o) => n.includes(o));
const shots = [];
for (const w of [1440, 1920]) {
  const s = w === 1440 ? '' : '-1920';
  shots.push(['stats' + s, '#/stats', { width: w, fx: statsFx }]);
  shots.push(['stats-maps' + s, '#/stats', { width: w, fx: statsFx, click: ['.st-tab:has-text("Maps")'] }]);
  shots.push(['profiles' + s, '#/profiles', { width: w }]);
  shots.push(['library' + s, '#/library', { width: w, fx: playFx }]);
  shots.push(['home' + s, '#/home', { width: w, fx: homeFx }]);
}
for (const [n, h, o] of shots) if (run(n)) await shoot(`${n}-${sfx}`, h, o);
