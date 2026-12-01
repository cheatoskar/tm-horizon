import { test } from 'node:test';
import assert from 'node:assert/strict';
import { withoutAnswered } from './serverMerge.ts';

const h = (o: Record<string, unknown>) => ({ game: 'tmuf', address: null, login: null, source: 'hub-poll', ...o }) as { game: string | null; address: string | null; login: string | null; source: string; id?: string };

test('hub rows already answered by the launcher query are dropped, by address or login', () => {
  const hub = [h({ id: 'a', address: 'Game.100TMX.com:2351' }), h({ id: 'b', login: 'Some_Login' }), h({ id: 'c', address: '9.9.9.9:2350', login: 'new' })];
  const out = withoutAnswered(hub, { tmuf: [{ address: 'game.100tmx.com:2351' }, { address: '1.1.1.1:1', login: 'some_login' }] });
  assert.deepEqual(out.map((x) => x.id), ['c']);
});

test('same address on another game, community and other-game rows stay', () => {
  const hub = [h({ id: 'a', game: 'tmnf', address: '1.1.1.1:1' }), h({ id: 'b', source: 'community', address: '1.1.1.1:1' }), h({ id: 'c', game: 'tm2-canyon', source: 'maniaplanet', address: '1.1.1.1:1' })];
  assert.equal(withoutAnswered(hub, { tmuf: [{ address: '1.1.1.1:1' }] }).length, 3);
});

test('nothing answered: everything stays', () => {
  const hub = [h({ id: 'a', address: '1.1.1.1:1' })];
  assert.equal(withoutAnswered(hub, {}).length, 1);
});
