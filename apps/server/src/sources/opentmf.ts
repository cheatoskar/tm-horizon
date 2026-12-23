// OpenTMF plugin packages from GitHub releases into the `opentmf` block of the signed index.
//
// One release per plugin version serves both hosts: the Horizon files stay as they are, and the same release carries
// one ZIP per OpenTMF platform, named "<id>-<version>-<platform>.zip" (platform windows-x64, linux-x64, android-arm64,
// macos-arm64 or any; "<id>-<version>-opentmf[-<platform>].zip" is read too), plus a SHA256SUMS file. Everything in the
// block comes from the release: id, version and platform from the file name, the hash from SHA256SUMS (and the
// downloaded bytes must match it), kind, abi, min_host, name, description, author, dependencies and the icon from the
// plugin.json at the ZIP's root. Nothing is kept by hand. Which repositories and which plugin ids count is
// OPENTMF_SOURCES (config.ts); other assets are never read. The block has OpenTMF's own index format
// (TMLoader api 1, game "OpenTMF"), so OpenTMF hands it to its index reader unchanged.
import type { HubOpentmfIndex, HubOpentmfProduct, HubOpentmfVersion, OpentmfPlatform } from '@tm-hub/shared/hub';
import type { Config } from '../config.ts';
import type { Ctx } from '../ctx.ts';
import { extractEntry, readEntries } from '../checks/zip.ts';
import { imageInfo, stripMetadata } from '../services/images.ts';
import { addMinutes, compareVersions, nowIso, parseJson, sha256hex } from '../util.ts';
import { downloadAsset, getReleases, parseGithubRepo, type GhAsset, type GhRelease } from './github.ts';

export interface OpentmfSource { repo: string; ids: string[] }

/** Plugin id rule of OpenTMF (crates/tmf-launcher/src/mods/package.rs valid_id). */
const ID_RE = /^[a-z0-9-]{1,64}$/;
const PLATFORMS = ['windows-x64', 'linux-x64', 'android-arm64', 'macos-arm64', 'any'] as const;
const KINDS = ['native', 'script', 'shader'] as const;
/** Plain x.y.z only: a pre-release suffix could not be told apart from the platform in the file name. */
const VERSION = /^\d+\.\d+\.\d+$/;
const ASSET_TAIL = new RegExp(`^(\\d+\\.\\d+\\.\\d+)(?:-opentmf)?(?:-(${PLATFORMS.join('|')}))?\\.zip$`);
const SUMS = /^(?:.*[-_.])?sha256sums(?:\.txt)?$/i;
const MAX_MANIFEST = 256 * 1024;
const MAX_ICON = 1024 * 1024;
/** Versions kept per plugin and platform (newest first). */
const KEEP = 10;

/** "<repository URL>=<id>,<id>;..." -> sources. Throws on a malformed entry or an id listed twice. */
export function parseOpentmfSources(s: string): OpentmfSource[] {
  const out: OpentmfSource[] = [];
  const seen = new Set<string>();
  for (const part of s.split(';').map((x) => x.trim()).filter(Boolean)) {
    const eq = part.lastIndexOf('=');
    const repo = eq > 0 ? parseGithubRepo(part.slice(0, eq)) : null;
    const ids = eq > 0 ? part.slice(eq + 1).split(',').map((x) => x.trim()).filter(Boolean) : [];
    if (!repo || !ids.length || ids.some((id) => !ID_RE.test(id))) throw new Error(`OPENTMF_SOURCES: "${part}" is not "<GitHub repository URL>=<id>,<id>"`);
    for (const id of ids) {
      if (seen.has(id)) throw new Error(`OPENTMF_SOURCES: plugin id ${id} is listed twice`);
      seen.add(id);
    }
    out.push({ repo, ids });
  }
  return out;
}

function sourcesOf(cfg: Config): OpentmfSource[] {
  try {
    return parseOpentmfSources(cfg.OPENTMF_SOURCES);
  } catch (e) {
    console.error('[hub] opentmf', (e as Error).message);
    return [];
  }
}

export interface OpentmfAssetName { id: string; version: string; platform: OpentmfPlatform | null }

/** Id, version and platform of an OpenTMF package file name, for one of `ids`; null for every other file. */
export function matchOpentmfAsset(name: string, ids: string[]): OpentmfAssetName | null {
  for (const id of ids) {
    if (!name.startsWith(`${id}-`)) continue;
    const m = ASSET_TAIL.exec(name.slice(id.length + 1));
    if (m) return { id, version: m[1]!, platform: (m[2] as OpentmfPlatform | undefined) ?? null };
  }
  return null;
}

/**
 * The release without its OpenTMF packages, for the Horizon crawler (crawler.ts): they must never become a Horizon
 * version or make the asset choice ambiguous. Only for the repositories in OPENTMF_SOURCES.
 */
export function withoutOpentmfAssets(cfg: Config, repo: string, releases: GhRelease[]): GhRelease[] {
  const src = sourcesOf(cfg).find((s) => s.repo.toLowerCase() === repo.toLowerCase());
  if (!src) return releases;
  return releases.map((r) => ({ ...r, assets: r.assets.filter((a) => !matchOpentmfAsset(a.name, src.ids)) }));
}

/** SHA256SUMS text -> file name (without folders) -> lower-case hash. */
export function parseSums(text: string): Map<string, string> {
  const out = new Map<string, string>();
  for (const line of text.split(/\r?\n/)) {
    const m = /^([0-9a-fA-F]{64})\s+\*?(.+?)\s*$/.exec(line);
    if (m) out.set(m[2]!.replace(/^.*[\\/]/, ''), m[1]!.toLowerCase());
  }
  return out;
}

// ---------------------------------------------------------------- one package

export interface OpentmfEntry {
  repo: string;
  tag: string;
  published: string;
  changelog: string;
  id: string;
  version: string;
  platform: OpentmfPlatform;
  url: string;
  sha256: string;
  size: number;
  kind: (typeof KINDS)[number];
  abi: number;
  min_host?: string;
  dependencies: { id: string; version: string | null }[];
  name: string;
  author: string;
  description: string;
  homepage: string;
  /** Storage key of the icon from the ZIP. */
  icon?: string;
}

const str = (v: unknown, max: number) => (typeof v === 'string' ? v.trim().slice(0, max) : '');

/**
 * Checks one downloaded package against its file name and reads its plugin.json (OpenTMF docs/PLUGIN-API.md 11.1):
 * plugin.json at the root, same id and version as the file name, kind native|script|shader, abi, games with "opentmf"
 * or "all"; native: the file name names the platform and the ZIP holds binaries[platform]; script and shader: "any".
 * Every entry is unpacked once (strict reader: no unsafe names, sizes and checksums must hold).
 */
export function readOpentmfPackage(data: Buffer, want: OpentmfAssetName): { manifest: Record<string, unknown>; platform: OpentmfPlatform; icon: Buffer | null } {
  const entries = readEntries(data).filter((e) => !e.isDir);
  const files = new Map<string, Buffer>();
  for (const e of entries) files.set(e.name, extractEntry(data, e));
  const raw = files.get('plugin.json');
  if (!raw) throw new Error('no plugin.json at the root of the ZIP');
  if (raw.length > MAX_MANIFEST) throw new Error('plugin.json is too large');
  let manifest: Record<string, unknown>;
  try {
    manifest = JSON.parse(raw.toString('utf8').replace(/^\uFEFF/, '')) as Record<string, unknown>;
  } catch {
    throw new Error('plugin.json is not valid JSON');
  }
  if (!manifest || typeof manifest !== 'object' || Array.isArray(manifest)) throw new Error('plugin.json is not an object');
  if (manifest.id !== want.id) throw new Error(`plugin.json id "${String(manifest.id)}" differs from the file name (${want.id})`);
  if (manifest.version !== want.version || !VERSION.test(want.version)) throw new Error(`plugin.json version "${String(manifest.version)}" differs from the file name (${want.version})`);
  const kind = manifest.kind as OpentmfEntry['kind'];
  if (!KINDS.includes(kind)) throw new Error(`plugin.json kind "${String(manifest.kind)}" is not native, script or shader`);
  if (!Number.isInteger(manifest.abi) || (manifest.abi as number) < 1) throw new Error('plugin.json abi is missing or not a whole number');
  const games = Array.isArray(manifest.games) ? manifest.games : [];
  if (!games.includes('opentmf') && !games.includes('all')) throw new Error('plugin.json games does not list "opentmf"');
  if (manifest.min_host !== undefined && (typeof manifest.min_host !== 'string' || !VERSION.test(manifest.min_host))) throw new Error('plugin.json min_host is not x.y.z');
  let platform: OpentmfPlatform;
  if (kind === 'native') {
    if (!want.platform || want.platform === 'any') throw new Error('a native package needs its platform in the file name');
    platform = want.platform;
    const bins = manifest.binaries as Record<string, unknown> | undefined;
    const bin = bins && typeof bins === 'object' ? bins[platform] : undefined;
    if (typeof bin !== 'string' || !files.has(bin)) throw new Error(`the ZIP has no ${platform} binary (plugin.json binaries.${platform})`);
  } else {
    if (want.platform && want.platform !== 'any') throw new Error(`a ${kind} package is for every platform; name it ${want.id}-${want.version}-any.zip`);
    platform = 'any';
  }
  const iconName = str(manifest.icon, 200);
  const icon = iconName ? files.get(iconName) ?? null : null;
  return { manifest, platform, icon };
}

async function storeIcon(ctx: Ctx, data: Buffer | null): Promise<string | undefined> {
  if (!data || data.length > MAX_ICON) return undefined;
  const info = imageInfo(data);
  if (!info || info.width > 1024 || info.height > 1024) return undefined;
  const clean = stripMetadata(data, info.type);
  const key = `images/${sha256hex(clean)}.${info.type === 'jpeg' ? 'jpg' : info.type}`;
  await ctx.storage.put(key, clean, `image/${info.type}`);
  return key;
}

async function readAsset(ctx: Ctx, repo: string, rel: GhRelease, a: GhAsset, want: OpentmfAssetName, sums: Map<string, string>): Promise<OpentmfEntry> {
  const expected = sums.get(a.name);
  if (!expected) throw new Error('not listed in the release\'s SHA256SUMS');
  const data = await downloadAsset(ctx, a.url, ctx.cfg.MAX_UPLOAD_MB * 1048576);
  const sha = sha256hex(data);
  if (sha !== expected) throw new Error(`SHA-256 ${sha} differs from SHA256SUMS (${expected})`);
  const { manifest: m, platform, icon } = readOpentmfPackage(data, want);
  const deps = (Array.isArray(m.dependencies) ? m.dependencies : [])
    .map((d) => (d && typeof d === 'object' ? d as Record<string, unknown> : {}))
    .filter((d) => typeof d.id === 'string' && ID_RE.test(d.id))
    .map((d) => ({ id: d.id as string, version: typeof d.version === 'string' ? d.version.slice(0, 40) : null }));
  const homepage = str(m.homepage, 300);
  return {
    repo, tag: rel.tag, published: rel.published ?? nowIso(), changelog: (rel.body ?? '').slice(0, 2000),
    id: want.id, version: want.version, platform, url: a.url, sha256: sha, size: data.length,
    kind: m.kind as OpentmfEntry['kind'], abi: m.abi as number, ...(typeof m.min_host === 'string' ? { min_host: m.min_host } : {}),
    dependencies: deps, name: str(m.name, 80) || want.id, author: str(m.author, 120), description: str(m.description, 600),
    homepage: /^https:\/\//i.test(homepage) ? homepage : `https://github.com/${repo}`,
    ...(await storeIcon(ctx, icon).then((k) => (k ? { icon: k } : {}), () => ({}))),
  };
}

// ---------------------------------------------------------------- state (kv) and the block

interface RepoState { etag: string | null; checked: string | null; next: string | null; error: string | null; failed: Record<string, string> }
export interface OpentmfState { repos: Record<string, RepoState>; entries: OpentmfEntry[] }

const STATE_KEY = 'opentmf.state';

export async function loadOpentmfState(ctx: Ctx): Promise<OpentmfState> {
  const row = await ctx.db.selectFrom('kv').select('value').where('key', '=', STATE_KEY).executeTakeFirst();
  const s = parseJson<Partial<OpentmfState>>(row?.value, {});
  return { repos: s.repos ?? {}, entries: s.entries ?? [] };
}

async function saveState(ctx: Ctx, s: OpentmfState) {
  const value = JSON.stringify(s);
  const r = await ctx.db.updateTable('kv').set({ value }).where('key', '=', STATE_KEY).executeTakeFirst();
  if (!Number(r.numUpdatedRows)) await ctx.db.insertInto('kv').values({ key: STATE_KEY, value }).execute();
}

/** The index block from the stored entries, only for the repositories and ids still in OPENTMF_SOURCES; undefined when empty. */
export function opentmfBlock(ctx: Ctx, entries: OpentmfEntry[]): HubOpentmfIndex | undefined {
  const allowed = new Set(sourcesOf(ctx.cfg).flatMap((s) => s.ids.map((id) => `${s.repo.toLowerCase()}#${id}`)));
  const list = entries.filter((e) => allowed.has(`${e.repo.toLowerCase()}#${e.id}`));
  if (!list.length) return undefined;
  const products: Record<string, HubOpentmfProduct> = {};
  for (const id of [...new Set(list.map((e) => e.id))].sort()) {
    const es = list.filter((e) => e.id === id).sort((a, b) => compareVersions(b.version, a.version) || a.platform.localeCompare(b.platform));
    const top = es[0]!;
    const versions: Record<string, HubOpentmfVersion> = {};
    for (const e of es) {
      versions[`${e.version}+${e.platform}`] = {
        platform: e.platform, abi: e.abi, ...(e.min_host ? { min_host: e.min_host } : {}), executable: 'plugin.json', dependencies: e.dependencies,
        download_link: e.url, hash_sha256: e.sha256, size: e.size, changelog: e.changelog, tag: e.tag, published: e.published,
      };
    }
    products[id] = {
      name: top.name, author: top.author, type: 'modification', kind: top.kind, description: top.description,
      ...(top.icon ? { icon_link: ctx.storage.publicUrl(top.icon) } : {}), homepage: top.homepage, source: top.repo, versions,
    };
  }
  return { api: 1, game: 'OpenTMF', products };
}

export async function currentOpentmfBlock(ctx: Ctx): Promise<HubOpentmfIndex | undefined> {
  return opentmfBlock(ctx, (await loadOpentmfState(ctx)).entries);
}

// ---------------------------------------------------------------- the check

export interface OpentmfCheckResult { added: string[]; removed: string[]; failed: string[]; errors: string[]; changed: boolean }

const running = new WeakMap<Ctx, Promise<OpentmfCheckResult>>();

/**
 * Checks the due repositories (all with `force`): new packages come in, packages whose file or release is gone
 * leave. Releases marked as pre-release are not read. The caller rebuilds the index when `changed`.
 * A package that fails a check is reported once (moderation notice) and tried again only when its file changes
 * (size) or with `force`.
 */
export function checkOpentmf(ctx: Ctx, opts: { force?: boolean } = {}): Promise<OpentmfCheckResult> {
  const busy = running.get(ctx);
  if (busy) return busy;
  const p = checkInner(ctx, !!opts.force).finally(() => running.delete(ctx));
  running.set(ctx, p);
  return p;
}

async function checkInner(ctx: Ctx, force: boolean): Promise<OpentmfCheckResult> {
  const res: OpentmfCheckResult = { added: [], removed: [], failed: [], errors: [], changed: false };
  const sources = sourcesOf(ctx.cfg);
  if (!sources.length) return res;
  const st = await loadOpentmfState(ctx);
  const now = nowIso();
  const drop = (pred: (e: OpentmfEntry) => boolean) => {
    const gone = st.entries.filter(pred);
    if (!gone.length) return;
    st.entries = st.entries.filter((e) => !pred(e));
    for (const e of gone) res.removed.push(`${e.id} ${e.version}+${e.platform}`);
    res.changed = true;
  };
  for (const src of sources) {
    const rs: RepoState = (st.repos[src.repo] ??= { etag: null, checked: null, next: null, error: null, failed: {} });
    rs.failed ??= {};
    if (!force && rs.next && rs.next > now) continue;
    try {
      const r = await getReleases(ctx, src.repo, force ? null : rs.etag);
      if (r.status === 404) throw new Error('repository not found (deleted, renamed or private)');
      if (r.status !== 304) {
        const listed = r.releases.filter((x) => !x.prerelease);
        // The list holds the newest releases only: a release missing from it is gone only when it is newer than the
        // oldest one listed, or when the list is not full.
        const full = r.releases.length >= 10;
        const oldest = r.releases.reduce((m, x) => (x.published && x.published < m ? x.published : m), '9999');
        drop((e) => e.repo === src.repo && !listed.some((x) => x.tag === e.tag) && (!full || e.published >= oldest));
        const failed: Record<string, string> = {};
        for (const rel of listed) {
          const assets = rel.assets.map((a) => ({ a, m: matchOpentmfAsset(a.name, src.ids) })).filter((x): x is { a: GhAsset; m: OpentmfAssetName } => !!x.m);
          // A file deleted or replaced (other size) in the release leaves.
          drop((e) => e.repo === src.repo && e.tag === rel.tag && !assets.some((x) => x.a.url === e.url && x.a.size === e.size));
          const todo = assets.filter((x) => !st.entries.some((e) => e.url === x.a.url));
          if (!todo.length) continue;
          let sums: Map<string, string> | null = null;
          let sumsError = '';
          try {
            sums = new Map();
            for (const s of rel.assets.filter((a) => SUMS.test(a.name))) {
              for (const [n, h] of parseSums((await downloadAsset(ctx, s.url, 1048576)).toString('utf8'))) {
                if (sums.has(n) && sums.get(n) !== h) throw new Error(`two SHA256SUMS files disagree about ${n}`);
                sums.set(n, h);
              }
            }
            if (!sums.size) throw new Error('the release has no SHA256SUMS');
          } catch (e) {
            sums = null;
            sumsError = (e as Error).message;
          }
          for (const x of todo) {
            const key = `${x.a.url}#${x.a.size}`;
            if (!force && rs.failed[key]) { failed[key] = rs.failed[key]!; continue; }
            try {
              if (!sums) throw new Error(sumsError);
              const e = await readAsset(ctx, src.repo, rel, x.a, x.m, sums);
              if (st.entries.some((o) => o.id === e.id && o.version === e.version && o.platform === e.platform)) throw new Error(`${e.id} ${e.version}+${e.platform} is already listed from another file`);
              st.entries.push(e);
              res.added.push(`${e.id} ${e.version}+${e.platform}`);
              res.changed = true;
            } catch (e) {
              const msg = (e as Error).message.slice(0, 300);
              failed[key] = msg;
              res.failed.push(`${rel.tag}/${x.a.name}: ${msg}`);
              if (!rs.failed[key]) await ctx.notify({ kind: 'source-error', text: `OpenTMF package ${x.a.name} of ${src.repo}@${rel.tag} not listed: ${msg}` });
            }
          }
        }
        rs.failed = failed;
        rs.etag = r.etag;
      }
      rs.error = null;
      rs.next = addMinutes(now, ctx.cfg.CRAWL_ACTIVE_MIN);
    } catch (e) {
      const msg = (e as Error).message.slice(0, 300);
      res.errors.push(`${src.repo}: ${msg}`);
      if (!rs.error) await ctx.notify({ kind: 'source-error', text: `OpenTMF source ${src.repo}: ${msg}` });
      rs.error = msg;
      rs.next = addMinutes(now, ctx.cfg.CRAWL_QUIET_MIN);
    }
    rs.checked = now;
  }
  // Keep the newest KEEP versions per plugin and platform.
  const groups = new Map<string, OpentmfEntry[]>();
  for (const e of st.entries) groups.set(`${e.id}+${e.platform}`, [...(groups.get(`${e.id}+${e.platform}`) ?? []), e]);
  for (const g of groups.values()) {
    const old = g.sort((a, b) => compareVersions(b.version, a.version)).slice(KEEP);
    if (old.length) drop((e) => old.includes(e));
  }
  await saveState(ctx, st);
  return res;
}

/** GitHub webhook: a release was published in `repo`; true when it is an OpenTMF source (checked at the next run). */
export async function opentmfDue(ctx: Ctx, repo: string): Promise<boolean> {
  const src = sourcesOf(ctx.cfg).find((s) => s.repo.toLowerCase() === repo.toLowerCase());
  if (!src) return false;
  const st = await loadOpentmfState(ctx);
  const rs = st.repos[src.repo];
  if (rs) {
    rs.next = null;
    rs.etag = null;
    await saveState(ctx, st);
  }
  return true;
}
