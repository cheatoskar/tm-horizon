// Home page only (dark/light, 1100/1440/1920 wide) with extra event posts. node tools/shoot-home.mjs <outDir> <suffix>
// Based on shoot-rework.mjs. Launcher rework r1: full-page screenshots of Settings, Home, News, Stats (loaded and loading), the game
// overview and the game Mods tab (list and tiles), dark and light, with a fake native backend (nothing is written).
// Needs a `vite preview` on port 4174 (or HUB_URL).
//   node tools/shoot-rework.mjs <outDir> [filter...]
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

const require = createRequire(path.join(os.homedir(), 'tools', 'playwright', 'package.json'));
const { chromium } = require('playwright');
const here = path.dirname(fileURLToPath(import.meta.url));
const out = process.argv[2] || path.join(here, '..', '..', '..', 'screens', 'rework');
fs.mkdirSync(out, { recursive: true });
const sfx = process.argv[3] || 'now';
const BASE = process.env.HUB_URL || 'http://localhost:4174/';
const snapshot = JSON.parse(fs.readFileSync(path.join(here, '..', 'src', 'generated', 'snapshot.json'), 'utf8'));

const now = Date.now();
const day = 86_400_000;
const iso = (ms) => new Date(ms).toISOString().slice(0, 10);
const ago = (d) => new Date(now - d * day).toISOString();
const map = (family, uid, name, env, runs, bestMs, campaign, lastDays) => ({
  family, uid, name, env, runs, bestMs, bestRespawns: 0, bestAt: now - lastDays * day, lastAt: now - lastDays * day, finishes: null, starts: null, respawns: null, hostBestMs: null, cleanRuns: runs, cleanBestMs: bestMs, campaign,
});
const report = {
  games: [
    { family: 'forever', seconds: { tmnf: 5, tmuf: 3024 }, sessions: 4, lastPlayed: now - day, maps: 2, runs: 21, finishes: null, respawns: null, folders: [], hostEvents: false, profileSeconds: 1400000, beforeSeconds: 1397000, profiles: [{ name: 'me', seconds: 1380263 }] },
    { family: 'maniaplanet', seconds: { 'tm2-stadium': 40 }, sessions: 1, lastPlayed: now - day, maps: 1, runs: 40, finishes: null, respawns: null, folders: [], hostEvents: false },
    { family: 'tmn-eswc', seconds: { 'tmn-eswc': 1551 }, sessions: 6, lastPlayed: now - 2 * day, maps: 1, runs: 4, finishes: null, respawns: null, folders: [], hostEvents: false },
  ],
  maps: [
    map('maniaplanet', 'f1cOLRy8AGBdReGaRhSRiL59IY2', '$fff$sB02', 'Stadium', 40, 26560, true, 1),
    map('forever', 'b4ubJL0Aayrg7aqhe0RwI4jBQR1', 'B02-Race', 'Stadium', 12, 26190, true, 2),
    map('forever', 'P_o6KQMKdkg4Hyr47rPtjLE7TD3', 'Speed Snake', 'Stadium', 9, 36170, false, 3),
  ],
  days: Array.from({ length: 30 }, (_, i) => ({ day: iso(now - i * day), family: 'forever', seconds: (i * 37 % 7) * 900 })).filter((d) => d.seconds > 0),
  files: 2140, foreign: 310, duplicates: 42, pending: 0, indexing: false, newFiles: 0, parsedFiles: 0, playtimeSince: now - 3 * day,
  timeline: Array.from({ length: 12 }, (_, i) => ({ month: new Date(now - i * 30 * day).toISOString().slice(0, 7), family: 'forever', runs: 10 + (i * 13) % 25, pbs: (i * 7) % 6 })),
  runDays: Array.from({ length: 120 }, (_, i) => ({ day: iso(now - i * 3 * day), family: 'forever', runs: 1 + (i * 5) % 6, pbs: i % 4 === 0 ? 1 : 0 })),
  copies: [], copy: null, generatedAt: new Date(now).toISOString(),
};
const post = (id, game, host, title, d, image, teaser) => ({ id, game, host, title, date: ago(d), author: 'Nadeo', teaser, image, link: 'https://example.invalid/' + id });
const posts = [
  post('p1', 'tmuf', 'tmuf.exchange', 'MTC November 2026 - sign up', 2, 'art/news-1.jpg', 'Sign up now for the November cup, ten maps, ten days.'),
  post('p2', 'tm2020', 'trackmania.exchange', 'New campaign tracks arrive this week', 3, 'art/news-2.jpg', 'Four new tracks for everyone.'),
  post('p3', 'tmnf', 'tmnf.exchange', 'Map of the week: Lakeside Drift', 5, 'art/news-3.jpg', 'A long drift track with a hard final.'),
  post('p4', 'tm2-stadium', 'tm.mania.exchange', 'Stadium2 relay results', 6, 'art/news-4.jpg', 'Results and replays of the relay.'),
  post('p5', 'tm-sunrise', 'sunrise.example', 'Sunrise community track pack', 9, null, 'A new pack of 25 tracks.'),
  post('p6', 'tmnf', 'tmnf.exchange', 'Competition Patch 2.0 required from November 19th', 12, 'art/pack-1.jpg', 'TMX now needs the latest Competition Patch for replay uploads.'),
  { ...post('e1', 'tmnf', 'tmnf.exchange', 'Cup of the week: sign up', 1, null, 'Weekly cup.'), event: true, eventDate: iso(now + 3 * day) },
  { ...post('e2', 'tm2-stadium', 'tm.mania.exchange', 'Stadium2 weekend race', 1, null, 'Race.'), event: true, eventDate: iso(now + 5 * day) },
  { ...post('e3', 'tm2020', 'trackmania.exchange', 'Campaign cup', 2, null, 'Cup.'), event: true, eventDate: iso(now + 6 * day) },
  post('p7', 'tmuf', 'tmuf.exchange', 'Track builders wanted', 14, 'art/pack-2.jpg', 'Join the builders club.'),
];
const media = {
  folders: [],
  items: ['news-1', 'news-2', 'news-3', 'news-4', 'pack-1', 'pack-2'].map((n, i) => ({ path: `art/${n}.jpg`, name: `${n}.jpg`, kind: i % 3 === 2 ? 'video' : 'image', game: 'forever', source: 'x', size: 1000 + i, modified: ago(i), folder: 'x', preview: true })),
};

const settings = (theme, modsView) => ({ hubUrl: '', updateUrl: '', tmloaderDir: null, eswcUseLauncher: false, useLauncher: { tmuf: true }, protocolAsked: true, extraFolders: [], foundInstalls: [], installerHashes: {}, discordAppId: '', discordPresence: true, discordTas: true, coverDownloads: false, language: process.env.LANG_UI || 'en', theme, accent: 'orange', density: 'normal', modsView, defaultGame: '', playFromHome: false, tickExe: null, updateChannel: 'stable', updateAtStart: true, selectedInstall: {}, linux: {}, setupDone: true, consoles: {}, suggestionsDismissed: [] });
const fixtures = (theme, modsView, pending) => ({
  app_info: { version: '0.5.5', platform: 'windows', tmloaderRoot: null, tmloaderDefault: null, embeddedProfile: 'C:\\x', clipsDir: null, dataDir: 'C:\\Users\\me\\AppData\\Local\\com.tmhorizon.launcher', protocolCommand: null, protocolExpected: 'x', pendingLinks: [], pendingFiles: [], discordAvailable: true, settings: settings(theme, modsView) },
  cached_snapshot: snapshot, scan: snapshot, tml_snapshot: snapshot,
  playtime_all: { games: { tmuf: { seconds: 52000, sessions: 30, lastPlayed: now - day } } },
  op_catalog: [], op_installed: { openplanet: false, dir: null, plugins: [] }, more_projects: [],
  gbx_assoc_status: { on: false, current: null, userChoice: null, userChoiceOurs: false }, take_pending_files: [],
  client_bridge_status: { port: null, paired: [], asks: [] }, suggestions_done: [],
  horizon_targets: [], instances_list: [], list_instances: [],
  optimize_state: { supported: true, reason: null, exe: 'x', fso: true, dpi: false, gpu: true, canUndo: true },
  horizon_tml_status: { tmloader: true, installed: ['0.3.1'], source: { kind: 'github' }, update: false, profilesOn: [], profiles: [], plugins: [], hostRoot: null, hasLog: false },
  stats_report: pending ? '__pending__' : report, stats_tmx: [],
  exchange_news: posts, horizon_news: [post('h1', 'tmuf', 'github', 'TM Horizon 0.5.5 is out', 1, 'art/news-2.jpg', 'Faster start, new Settings, a calmer look.')],
  media_list: media, img_cache_info: { bytes: 2e7, files: 340, max: 5e8 },
});

async function shoot(name, hash, { theme = 'dark', modsView = 'tiles', pending = false, click = [], width = 1440 } = {}) {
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
        if (cmd === 'media_thumb') return args.path;
        if (cmd in fx) { if (fx[cmd] === '__pending__') return new Promise(() => {}); return fx[cmd]; }
        if (/(^list|_list)$/.test(cmd)) return [];
        return null;
      },
    };
    window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  }, { fx: fixtures(theme, modsView, pending) });
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(BASE + hash, { waitUntil: 'load' });
  await page.waitForTimeout(2500);
  for (const c of click) { await page.locator(c).first().click(); await page.waitForTimeout(700); }
  if (process.env.PROBE) console.log(JSON.stringify(await page.evaluate(process.env.PROBE)));
  await page.addStyleTag({ content: 'html, body, #root, .app, .main, .content { height: auto !important; max-height: none !important; overflow: visible !important; }' });
  await page.waitForTimeout(300);
  await page.screenshot({ path: path.join(out, name + '.png'), fullPage: true });
  console.log('saved', name, errors.length ? 'errors: ' + errors.slice(0, 2).join(' | ') : '');
  await browser.close();
}

const only = process.argv.slice(4);
for (const theme of ['dark', 'light']) for (const width of [1440, 1920, 1100]) if (!only.length || only.includes(String(width))) await shoot(`home-${theme}-${width}-${sfx}`, '#/home', { theme, width });
