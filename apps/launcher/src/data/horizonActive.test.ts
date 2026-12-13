import { test } from 'node:test';
import assert from 'node:assert/strict';
import { horizonActive, legacyActiveOf, pickInstallDir } from './horizonActive.ts';

const pl = (id: string, o: Record<string, unknown> = {}) => ({ id, name: id, installed: '1.0', enabled: true, ...o });

test('client with its switched-on modules (names) and other plugins (own entries), shown names', () => {
  const a = horizonActive({ installed: '0.4.0', loader: 'horizon', plugins: [pl('some-mod'), pl('eswc-autosave', { name: 'ESWC Autosave' }), pl('clock', { enabled: false }), pl('wr-hunter', { installed: null }), pl('tmvs')] })!;
  assert.equal(a.version, '0.4.0');
  assert.deepEqual(a.modules.map((p) => p.name), ['Autosave & Login-Fix']);
  assert.deepEqual(a.plugins.map((p) => p.id), ['some-mod', 'tmvs']);
});

test('no client, or another loader: nothing to list', () => {
  assert.equal(horizonActive({ installed: null, loader: 'none', plugins: [] }), null);
  assert.equal(horizonActive({ installed: '0.4.0', loader: 'other', plugins: [] }), null);
  assert.equal(horizonActive(null), null);
  assert.equal(horizonActive({ installed: null, loader: 'other', hostRunning: false, plugins: [pl('wr-hunter')] }), null);
});

test('client without an install record but a running loader still lists, version from host.dll if known', () => {
  const plugins = [pl('wr-hunter'), pl('tmvs')];
  const a = horizonActive({ installed: null, loader: 'other', hostRunning: true, hostVersion: null, plugins })!;
  assert.equal(a.version, null);
  assert.deepEqual(a.modules.map((m) => m.id), ['wr-hunter']);
  assert.equal(horizonActive({ installed: null, loader: 'other', hostRunning: true, hostVersion: '0.4.1', plugins })!.version, '0.4.1');
});

test('count: the client is 1 however many modules it has, plus other plugins and proxy mods', () => {
  const hz = horizonActive({ installed: '0.4.0', loader: 'horizon', plugins: [pl('wr-hunter'), pl('input-display'), pl('tmx-browser'), pl('legacy-randomizer'), pl('tmvs')] })!;
  const a = legacyActiveOf(hz, [{ id: 'TM Vibrant Shaders' }, { id: 'ESWC Autosave' }]);
  assert.deepEqual(a.proxy.map((m) => m.id), ['TM Vibrant Shaders'], 'autosave is a module of the client');
  assert.equal(a.count, 1 + 2 + 1);
  assert.equal(legacyActiveOf(horizonActive({ installed: '0.4.0', loader: 'horizon', plugins: [pl('wr-hunter'), pl('scripts')] }), []).count, 1);
  assert.equal(legacyActiveOf(null, [{ id: 'ESWC Autosave' }]).count, 1);
  assert.equal(legacyActiveOf(null, []).count, 0, 'nothing runs: the empty-state text shows');
});

// Cause of the Original/Sunrise lists: the Home list asked installs[0], Play (and the Horizon card) start the picked one.
test('the picked install folder wins over the first listed one', () => {
  const paths = ['C:\\Games\\Trackmania Original', '%USERPROFILE%\\Games\\TMO-horizon-test'];
  assert.equal(pickInstallDir(paths, '%USERPROFILE%/games/tmo-horizon-test'), paths[1]);
  assert.equal(pickInstallDir(paths, undefined), paths[0]);
  assert.equal(pickInstallDir(paths, 'D:\\gone'), paths[0]);
  assert.equal(pickInstallDir([], 'x'), '');
});
