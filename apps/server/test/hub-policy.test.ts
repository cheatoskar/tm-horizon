import { test } from 'node:test';
import assert from 'node:assert/strict';
import { hubPolicy, applyPolicy } from '../src/sources/catalog-import.ts';

const entry = (id: string, download: Record<string, string>) => ({ id, name: id, category: 'mod', games: ['tmnf'], installSpec: { kind: 'files', download } }) as never;

test('author releases are link only on the hub, licensed ones stay installable', () => {
  const entries = [
    entry('blockmover', { github: 'Timdz42/BlockMover', asset: 'BlockMover.zip' }),
    entry('shweetz', { url: 'https://github.com/Shweetz/TMInterfaceAngelScript/releases/download/v1.0.6/Shweetz.zip' }),
    entry('licensed', { github: 'BigBang1112/always-official', asset: 'a.zip' }),
  ];
  const p = hubPolicy({ linkOnly: { other: 'x' }, authorReleases: { 'timdz42/blockmover': 'no licence', 'Shweetz/TMInterfaceAngelScript': 'no licence' } }, entries);
  assert.deepEqual(Object.keys(p.linkOnly!).sort(), ['blockmover', 'other', 'shweetz']);
  assert.equal(applyPolicy(entries[0], p)!.installSpec, null);
  assert.ok(applyPolicy(entries[2], p)!.installSpec);
  assert.equal(hubPolicy({ linkOnly: {} }, entries).linkOnly!.blockmover, undefined);
});
