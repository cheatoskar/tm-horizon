// The `opentmf` block of the signed index: OpenTMF plugin ZIPs in the same GitHub release as the Horizon files,
// everything read from the release (file name, SHA256SUMS, plugin.json in the ZIP), the Horizon part untouched.
import { test, after } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { loadConfig } from '../src/config.ts';
import { createCtx } from '../src/ctx.ts';
import { loadSigningKey, verifyIndex } from '../src/index/sign.ts';
import { buildPayload, rebuildIndex } from '../src/services/hubindex.ts';
import { checkOpentmf, matchOpentmfAsset, parseOpentmfSources, parseSums, readOpentmfPackage, withoutOpentmfAssets } from '../src/sources/opentmf.ts';
import { RFC8032_TEST1_SEED } from '../scripts/make-index-fixtures.ts';
import { makeDemoPng, makeZip } from './helpers.ts';
import type { GhRelease } from '../src/sources/github.ts';

const dir = mkdtempSync(join(tmpdir(), 'opentmf-'));
after(() => rmSync(dir, { recursive: true, force: true }));

const sha = (b: Buffer) => createHash('sha256').update(b).digest('hex');
const icon = makeDemoPng(64, 64, [200, 60, 20]);
const manifest = (o: Record<string, unknown>) => JSON.stringify({
  id: 'wr-hunter', name: 'WR Hunter', version: '0.2.3', kind: 'native', abi: 1, games: ['opentmf'],
  binaries: { 'windows-x64': 'wr-hunter.dll', 'android-arm64': 'libwr-hunter.so' }, description: 'Splits against your PB.',
  author: 'The TM Horizon authors', icon: 'icon.png', ...o,
});
const native = (bin: string, o: Record<string, unknown> = {}) => makeZip([{ name: 'plugin.json', data: manifest(o) }, { name: 'icon.png', data: icon }, { name: bin, data: 'MZ-or-ELF' }]);
const shader = makeZip([
  { name: 'plugin.json', data: JSON.stringify({ id: 'tmvs-look', name: 'TM Vibrant Shaders: Look', version: '2.3.0', kind: 'shader', abi: 1, min_host: '0.6.0', games: ['opentmf'], permissions: ['shader'] }) },
  { name: 'look.wgsl', data: '// wgsl' },
]);

const DL = 'https://github.com/acme';
const files: Record<string, Buffer> = {
  [`${DL}/plugins/releases/download/v0.5.0/Horizon-Client-0.5.0-TMNF.zip`]: makeZip([{ name: 'x.txt', data: 'horizon' }]),
  [`${DL}/plugins/releases/download/v0.5.0/wr-hunter-0.2.3-windows-x64.zip`]: native('wr-hunter.dll'),
  [`${DL}/plugins/releases/download/v0.5.0/wr-hunter-0.2.3-android-arm64.zip`]: native('libwr-hunter.so'),
  [`${DL}/plugins/releases/download/v0.5.0/tmx-upload-0.1.0-windows-x64.zip`]: makeZip([{ name: 'plugin.json', data: '{}' }]),
  // id in plugin.json differs from the file name
  [`${DL}/plugins/releases/download/v0.5.0/input-display-0.3.1-windows-x64.zip`]: native('wr-hunter.dll'),
  [`${DL}/shaders/releases/download/v2.3.0/tmvs-look-2.3.0-opentmf.zip`]: shader,
  [`${DL}/shaders/releases/download/v2.3.0/TM-Vibrant-Shaders.zip`]: makeZip([{ name: 'x.txt', data: 'tmvs' }]),
};
const sums = (names: string[], wrong: string[] = []) => Buffer.from(names.map((n) => `${wrong.includes(n) ? 'f'.repeat(64) : sha(files[Object.keys(files).find((k) => k.endsWith('/' + n))!]!)}  ${n}`).join('\n') + '\n');
files[`${DL}/plugins/releases/download/v0.5.0/SHA256SUMS.txt`] = sums(['Horizon-Client-0.5.0-TMNF.zip', 'wr-hunter-0.2.3-windows-x64.zip', 'wr-hunter-0.2.3-android-arm64.zip', 'input-display-0.3.1-windows-x64.zip']);
files[`${DL}/shaders/releases/download/v2.3.0/SHA256SUMS`] = sums(['tmvs-look-2.3.0-opentmf.zip']);

const asset = (url: string) => ({ name: url.split('/').pop(), size: files[url]!.length, browser_download_url: url, download_count: 0 });
let pluginAssets = Object.keys(files).filter((u) => u.includes('/plugins/'));
const releases = (repo: string) => repo === 'plugins'
  ? [{ tag_name: 'v0.5.0', name: '0.5.0', prerelease: false, draft: false, published_at: '2026-12-21T10:00:00Z', body: 'Plugins for both hosts.', assets: pluginAssets.map(asset) },
    { tag_name: 'v0.6.0-beta.1', name: 'beta', prerelease: true, draft: false, published_at: '2026-12-21T11:00:00Z', body: '', assets: [] }]
  : [{ tag_name: 'v2.3.0', name: '2.3.0', prerelease: false, draft: false, published_at: '2026-12-20T10:00:00Z', body: 'Looks.', assets: Object.keys(files).filter((u) => u.includes('/shaders/')).map(asset) }];

const fakeFetch = (async (input: string | URL | Request) => {
  const url = String(input instanceof Request ? input.url : input);
  const m = /^https:\/\/api\.github\.com\/repos\/acme\/(plugins|shaders)\/releases/.exec(url);
  if (m) return new Response(JSON.stringify(releases(m[1]!)), { status: 200, headers: { 'content-type': 'application/json' } });
  if (files[url]) return new Response(new Uint8Array(files[url]!), { status: 200, headers: { 'content-length': String(files[url]!.length) } });
  return new Response('not found', { status: 404 });
}) as typeof fetch;

const SOURCES = 'https://github.com/acme/plugins=scripts,input-display,wr-hunter,tmx-browser;https://github.com/acme/shaders=tmvs-look';
async function setup(sources = SOURCES) {
  const cfg = loadConfig({ NODE_ENV: 'test', DATABASE_URL: 'sqlite::memory:', STORAGE_DIR: join(dir, `files-${Math.random()}`), OPENTMF_SOURCES: sources, HUB_PUBLIC_URL: 'https://hub.example/' });
  return createCtx(cfg, { key: loadSigningKey(RFC8032_TEST1_SEED), fetch: fakeFetch });
}

test('OPENTMF_SOURCES: the default lists the TM Horizon plugin repositories; tmx-upload is not in it', () => {
  const def = parseOpentmfSources(loadConfig({ NODE_ENV: 'test' }).OPENTMF_SOURCES);
  assert.deepEqual(def.map((s) => s.repo.split('/')[1]), ['horizon-client', 'legacy-randomizer', 'TM-Vibrant-Shaders']);
  assert.deepEqual(def.flatMap((s) => s.ids), ['scripts', 'input-display', 'wr-hunter', 'tmx-browser', 'legacy-randomizer', 'tmvs-look']);
  assert.deepEqual(parseOpentmfSources(''), []);
  assert.throws(() => parseOpentmfSources('https://github.com/a/b=x;https://github.com/a/c=x'), /twice/);
  assert.throws(() => parseOpentmfSources('https://example.org/a/b=x'), /not/);
  assert.throws(() => parseOpentmfSources('https://github.com/a/b=Bad_Id'), /not/);
});

test('asset names: <id>-<version>-<platform>.zip, also -opentmf; nothing else', () => {
  const ids = ['scripts', 'wr-hunter', 'tmvs-look'];
  assert.deepEqual(matchOpentmfAsset('wr-hunter-0.2.3-windows-x64.zip', ids), { id: 'wr-hunter', version: '0.2.3', platform: 'windows-x64' });
  assert.deepEqual(matchOpentmfAsset('wr-hunter-0.3.0-opentmf-android-arm64.zip', ids), { id: 'wr-hunter', version: '0.3.0', platform: 'android-arm64' });
  assert.deepEqual(matchOpentmfAsset('tmvs-look-2.3.0-any.zip', ids), { id: 'tmvs-look', version: '2.3.0', platform: 'any' });
  assert.deepEqual(matchOpentmfAsset('tmvs-look-2.3.0-opentmf.zip', ids), { id: 'tmvs-look', version: '2.3.0', platform: null });
  for (const n of ['tmx-upload-0.1.0-windows-x64.zip', 'Horizon-Client-0.5.0-TMNF.zip', 'scripts-0.2.2-beta.1-windows-x64.zip', 'scripts-0.2.2-windows-x86.zip', 'scripts-0.2.2-windows-x64.zip.sig', 'SHA256SUMS.txt']) {
    assert.equal(matchOpentmfAsset(n, ids), null, n);
  }
});

test('SHA256SUMS parsing: binary marker and folders are dropped', () => {
  const m = parseSums(`${'A'.repeat(64)} *android-arm64/x.zip\r\n${'b'.repeat(64)}  y.zip\nrubbish\n`);
  assert.equal(m.get('x.zip'), 'a'.repeat(64));
  assert.equal(m.get('y.zip'), 'b'.repeat(64));
  assert.equal(m.size, 2);
});

test('package checks: plugin.json against the file name and the platform', () => {
  const want = { id: 'wr-hunter', version: '0.2.3', platform: 'windows-x64' as const };
  assert.equal(readOpentmfPackage(native('wr-hunter.dll'), want).platform, 'windows-x64');
  assert.throws(() => readOpentmfPackage(native('libwr-hunter.so'), want), /no windows-x64 binary/);
  assert.throws(() => readOpentmfPackage(native('wr-hunter.dll'), { ...want, platform: 'any' }), /platform in the file name/);
  assert.throws(() => readOpentmfPackage(native('wr-hunter.dll', { version: '0.2.4' }), want), /version/);
  assert.throws(() => readOpentmfPackage(native('wr-hunter.dll', { kind: 'dll' }), want), /kind/);
  assert.throws(() => readOpentmfPackage(native('wr-hunter.dll', { abi: '1' }), want), /abi/);
  assert.throws(() => readOpentmfPackage(native('wr-hunter.dll', { games: ['forever'] }), want), /opentmf/);
  assert.throws(() => readOpentmfPackage(native('wr-hunter.dll', { min_host: '0.4' }), want), /min_host/);
  assert.throws(() => readOpentmfPackage(makeZip([{ name: 'wr-hunter/plugin.json', data: manifest({}) }]), want), /root/);
  assert.throws(() => readOpentmfPackage(makeZip([{ name: '../plugin.json', data: manifest({}) }]), want));
  assert.equal(readOpentmfPackage(shader, { id: 'tmvs-look', version: '2.3.0', platform: null }).platform, 'any');
  assert.throws(() => readOpentmfPackage(shader, { id: 'tmvs-look', version: '2.3.0', platform: 'windows-x64' }), /every platform/);
});

test('the Horizon crawler never sees the OpenTMF files of an OpenTMF source', () => {
  const cfg = loadConfig({ NODE_ENV: 'test', OPENTMF_SOURCES: SOURCES });
  const rel = releases('plugins')[0]!;
  const gh: GhRelease = { tag: rel.tag_name, name: rel.name, body: '', prerelease: false, draft: false, published: rel.published_at, assets: rel.assets.map((a) => ({ name: a.name!, size: a.size, url: a.browser_download_url, contentType: null })) };
  assert.deepEqual(withoutOpentmfAssets(cfg, 'acme/plugins', [gh])[0]!.assets.map((a) => a.name).sort(), ['Horizon-Client-0.5.0-TMNF.zip', 'SHA256SUMS.txt', 'tmx-upload-0.1.0-windows-x64.zip']);
  assert.equal(withoutOpentmfAssets(cfg, 'someone/else', [gh])[0]!.assets.length, gh.assets.length);
});

test('index: opentmf block from the releases, signed with the rest, Horizon part unchanged', async () => {
  const ctx = await setup();
  const plain = await setup('');
  const r = await checkOpentmf(ctx);
  assert.deepEqual(r.added.sort(), ['tmvs-look 2.3.0+any', 'wr-hunter 0.2.3+android-arm64', 'wr-hunter 0.2.3+windows-x64']);
  assert.deepEqual(r.failed.length, 1);
  assert.match(r.failed[0]!, /input-display-0\.3\.1-windows-x64\.zip: plugin.json id "wr-hunter" differs/);
  assert.equal(ctx.notices.filter((n) => n.kind === 'source-error').length, 1);
  assert.ok(r.changed);

  const signed = await rebuildIndex(ctx);
  const k = loadSigningKey(RFC8032_TEST1_SEED);
  const payload = verifyIndex(signed, [k.publicKey]);
  const o = payload.opentmf!;
  assert.equal(o.api, 1);
  assert.equal(o.game, 'OpenTMF');
  assert.deepEqual(Object.keys(o.products), ['tmvs-look', 'wr-hunter']);
  const wr = o.products['wr-hunter']!;
  assert.equal(wr.name, 'WR Hunter');
  assert.equal(wr.kind, 'native');
  assert.equal(wr.author, 'The TM Horizon authors');
  assert.equal(wr.homepage, 'https://github.com/acme/plugins');
  assert.match(wr.icon_link!, /^https:\/\/hub\.example\/files\/images\/[0-9a-f]{64}\.png$/);
  assert.deepEqual(Object.keys(wr.versions).sort(), ['0.2.3+android-arm64', '0.2.3+windows-x64']);
  const win = wr.versions['0.2.3+windows-x64']!;
  assert.equal(win.download_link, `${DL}/plugins/releases/download/v0.5.0/wr-hunter-0.2.3-windows-x64.zip`);
  assert.equal(win.hash_sha256, sha(files[win.download_link]!));
  assert.equal(win.abi, 1);
  assert.equal(win.min_host, undefined);
  assert.equal(win.executable, 'plugin.json');
  assert.equal(win.changelog, 'Plugins for both hosts.');
  const look = o.products['tmvs-look']!.versions['2.3.0+any']!;
  assert.equal(look.min_host, '0.6.0');
  assert.equal(o.products['tmvs-look']!.kind, 'shader');
  assert.equal(o.products['tmvs-look']!.icon_link, undefined);
  // OpenTMF's reader rules (docs/PLUGIN-API.md 11.2): key suffix = platform, https GitHub link, 64-hex hash.
  for (const p of Object.values(o.products)) for (const [key, v] of Object.entries(p.versions)) {
    assert.equal(key.split('+')[1], v.platform);
    assert.match(v.download_link, /^https:\/\/github\.com\//);
    assert.match(v.hash_sha256, /^[0-9a-f]{64}$/);
  }
  // Without OpenTMF sources the payload is the same minus the block.
  const a = await buildPayload(ctx, 1);
  const b = await buildPayload(plain, 1);
  const strip = (p: Record<string, unknown>) => ({ ...p, generated: '', expires: '', opentmf: undefined });
  assert.deepEqual(strip(a as never), strip(b as never));
  assert.equal('opentmf' in b, false);
  assert.deepEqual(Object.keys(a).slice(0, Object.keys(b).length), Object.keys(b), 'existing keys keep their order; opentmf comes last');

  // A second (forced) run changes nothing and reports the failed file only once.
  const again = await checkOpentmf(ctx, { force: true });
  assert.equal(again.changed, false);
  assert.equal(ctx.notices.filter((n) => n.kind === 'source-error').length, 1);
});

test('a file deleted from the release leaves the block; a hash that does not match SHA256SUMS never enters', async () => {
  const ctx = await setup();
  await checkOpentmf(ctx);
  pluginAssets = pluginAssets.filter((u) => !u.endsWith('wr-hunter-0.2.3-android-arm64.zip'));
  try {
    const r = await checkOpentmf(ctx, { force: true });
    assert.deepEqual(r.removed, ['wr-hunter 0.2.3+android-arm64']);
    const o = (await buildPayload(ctx, 1)).opentmf!;
    assert.deepEqual(Object.keys(o.products['wr-hunter']!.versions), ['0.2.3+windows-x64']);
  } finally {
    pluginAssets = Object.keys(files).filter((u) => u.includes('/plugins/'));
  }
  const sumsUrl = `${DL}/plugins/releases/download/v0.5.0/SHA256SUMS.txt`;
  const good = files[sumsUrl]!;
  files[sumsUrl] = sums(['wr-hunter-0.2.3-windows-x64.zip', 'wr-hunter-0.2.3-android-arm64.zip'], ['wr-hunter-0.2.3-windows-x64.zip']);
  try {
    const fresh = await setup();
    const r = await checkOpentmf(fresh);
    assert.ok(r.failed.some((f) => /wr-hunter-0\.2\.3-windows-x64\.zip: SHA-256 .* differs from SHA256SUMS/.test(f)), r.failed.join('\n'));
    assert.ok(r.failed.some((f) => /input-display.*not listed in the release's SHA256SUMS/.test(f)), r.failed.join('\n'));
    assert.deepEqual(Object.keys((await buildPayload(fresh, 1)).opentmf!.products['wr-hunter']!.versions), ['0.2.3+android-arm64']);
  } finally {
    files[sumsUrl] = good;
  }
});

test('a source taken out of OPENTMF_SOURCES drops out of the block', async () => {
  const ctx = await setup();
  await checkOpentmf(ctx);
  assert.ok((await buildPayload(ctx, 1)).opentmf);
  (ctx.cfg as { OPENTMF_SOURCES: string }).OPENTMF_SOURCES = 'https://github.com/acme/shaders=tmvs-look';
  assert.deepEqual(Object.keys((await buildPayload(ctx, 1)).opentmf!.products), ['tmvs-look']);
  (ctx.cfg as { OPENTMF_SOURCES: string }).OPENTMF_SOURCES = '';
  assert.equal((await buildPayload(ctx, 1)).opentmf, undefined);
});
