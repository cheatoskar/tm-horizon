import { test } from 'node:test';
import assert from 'node:assert/strict';
import { tmlModsDue, type DueMod } from './autoUpdates.ts';

const mod = (id: string, o: Partial<DueMod> = {}): DueMod => ({ id, type: 'modification', updateAvailable: true, latest: '2.0.0', remote: { versions: [{ download: 'https://x/' + id + '.zip' }] }, ...o });

test('updates mods a profile uses, with a newer download', () => {
  const profiles = [{ mods: [{ id: 'TMVS', version: null }, { id: 'Pinned', version: '1.0.0' }, { id: 'Horizon Host', version: null }, { id: 'Same', version: null }, { id: 'NoLink', version: null }, { id: 'Tool', version: null }] }];
  const mods = [
    mod('TMVS'),
    mod('Pinned'),
    mod('Unused'),
    mod('Horizon Host'),
    mod('Same', { updateAvailable: false }),
    mod('NoLink', { remote: { versions: [{ download: null }] } }),
    mod('Tool', { type: 'program' }),
  ];
  assert.deepEqual(tmlModsDue(profiles, mods), [{ id: 'TMVS', version: '2.0.0' }]);
});

test('a mod pinned in one profile and free in another is updated', () => {
  const profiles = [{ mods: [{ id: 'A', version: '1.0.0' }] }, { mods: [{ id: 'A', version: null }] }];
  assert.deepEqual(tmlModsDue(profiles, [mod('A')]), [{ id: 'A', version: '2.0.0' }]);
  assert.deepEqual(tmlModsDue([], [mod('A')]), []);
});
