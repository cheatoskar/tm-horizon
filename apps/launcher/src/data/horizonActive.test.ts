import { test } from 'node:test';
import assert from 'node:assert/strict';
import { horizonActive, pickHorizonDir } from './horizonActive.ts';

const pl = (id: string, o: Record<string, unknown> = {}) => ({ id, name: id, installed: '1.0', enabled: true, ...o });

test('client and its switched-on plugins, modules before mods, shown names', () => {
  const a = horizonActive({ installed: '0.4.0', loader: 'horizon', plugins: [pl('some-mod'), pl('eswc-autosave', { name: 'ESWC Autosave' }), pl('clock', { enabled: false }), pl('wr-hunter', { installed: null })] })!;
  assert.equal(a.version, '0.4.0');
  assert.deepEqual(a.plugins.map((p) => p.name), ['Autosave & Login-Fix', 'some-mod']);
  assert.deepEqual(a.plugins.map((p) => p.module), [true, false]);
});

test('no client, or another loader: nothing to list', () => {
  assert.equal(horizonActive({ installed: null, loader: 'none', plugins: [] }), null);
  assert.equal(horizonActive({ installed: '0.4.0', loader: 'other', plugins: [] }), null);
  assert.equal(horizonActive(null), null);
});

test('folder choice follows the card: saved install, then the one with the client, then the first', () => {
  const t = [{ dir: 'C:\\A', kind: 'install' as const, hostInstalled: null }, { dir: 'C:\\B', kind: 'install' as const, hostInstalled: '0.4.0' }];
  assert.equal(pickHorizonDir(t, 'c:/a'), 'C:\\A');
  assert.equal(pickHorizonDir(t), 'C:\\B');
  assert.equal(pickHorizonDir([t[0]!]), 'C:\\A');
  assert.equal(pickHorizonDir([]), null);
});
