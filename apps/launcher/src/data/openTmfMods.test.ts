import { test } from 'node:test';
import assert from 'node:assert/strict';
import { openTmfMods } from './openTmfMods.ts';

const v = (platform: string) => ({ platform }) as never;
const product = (name: string, versions: Record<string, never>, homepage = 'https://github.com/cheatoskar/horizon-client') =>
  ({ name, author: 'a', type: 'modification', kind: 'native', description: name + ' text', homepage, source: 'x/y', versions }) as never;
const index = {
  api: 1, game: 'OpenTMF',
  products: {
    wr: product('WR Hunter', { '0.9.0+windows-x64': v('windows-x64'), '0.10.0+windows-x64': v('windows-x64'), '0.11.0+android-arm64': v('android-arm64') }),
    phone: product('Phone only', { '1.0.0+android-arm64': v('android-arm64') }),
    look: product('A shader', { '2.0.0+any': v('any') }, 'javascript:alert(1)'),
  },
} as never;

test('newest version for this PC, sorted by name, phone packages left out', () => {
  assert.deepEqual(openTmfMods(index).map((m) => [m.id, m.version]), [['look', '2.0.0'], ['wr', '0.10.0']]);
  assert.deepEqual(openTmfMods(index, true).map((m) => m.id), ['look']);
});

test('only GitHub pages become a link; no block, no mods', () => {
  assert.equal(openTmfMods(index)[0].page, null);
  assert.deepEqual(openTmfMods(undefined), []);
});
