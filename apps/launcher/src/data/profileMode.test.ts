import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsName, findProfileName, freeProfileName, isTasProfile, profileFits, profilesShown, tasOnly } from './profileMode.ts';
import type { Profile } from './types.ts';

const prof = (name: string, mods: string[] = [], game = 'forever'): Profile =>
  ({ id: 'tml:' + name, game, name, mods: mods.map((id) => ({ id, version: null })), real: true });

const def = prof('default', ['CoreMod', 'TMInterface']);
const plain = prof('Race', ['CoreMod']);
const tm2 = prof('Stadium', ['TMInterface'], 'tm2-stadium');

test('a Forever profile with TMInterface is a TAS profile', () => {
  assert.ok(isTasProfile(def));
  assert.ok(!isTasProfile(plain));
  assert.ok(!isTasProfile(null));
});

test('play mode can use only profiles without TMInterface, TAS mode only those with it', () => {
  assert.equal(profileFits(def, 'play'), false);
  assert.equal(profileFits(plain, 'play'), true);
  assert.equal(profileFits(def, 'tas'), true);
  assert.equal(profileFits(plain, 'tas'), false);
  assert.equal(profileFits(tm2, 'play'), true, 'other games are not split');
});

test('play mode lists TAS profiles as "TAS only" instead of hiding them', () => {
  const all = [def, plain, tm2];
  assert.deepEqual(profilesShown(all, 'play').map((p) => p.name), ['default', 'Race', 'Stadium']);
  assert.deepEqual(profilesShown(all, 'tas').map((p) => p.name), ['default', 'Stadium']);
  assert.equal(tasOnly(def, 'play'), true);
  assert.equal(tasOnly(plain, 'play'), false);
  assert.equal(tasOnly(tm2, 'play'), false);
  assert.equal(tasOnly(def, 'tas'), false);
});

test('names are compared without case', () => {
  assert.equal(findProfileName(['default', 'Race'], 'Default'), 'default');
  assert.equal(findProfileName(['default', 'Race'], ' race '), 'Race');
  assert.equal(findProfileName(['default'], 'Other'), null);
});

test('a free name skips taken ones in any case', () => {
  assert.equal(freeProfileName(['default'], 'Default'), 'Default 2');
  assert.equal(freeProfileName(['default', 'DEFAULT 2'], 'Default'), 'Default 3');
  assert.equal(freeProfileName([], 'New profile'), 'New profile');
});

test('the backend refusal names the existing profile', () => {
  assert.equal(existsName('exists: default'), 'default');
  assert.equal(existsName('Invalid name: x'), null);
  assert.equal(existsName(undefined), null);
});
