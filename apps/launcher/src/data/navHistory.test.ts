import { test } from 'node:test';
import assert from 'node:assert/strict';

// A small browser: hash routes, history.back and the hashchange event.
const past = ['#/'];
let changed: (e: { oldURL: string }) => void = () => undefined;
const loc = {
  get hash() { return past[past.length - 1]; },
  set hash(h: string) { const oldURL = 'http://x/' + past[past.length - 1]; past.push('#' + h.replace(/^#/, '')); changed({ oldURL }); },
};
Object.assign(globalThis, {
  location: loc,
  document: { querySelector: () => null },
  history: { back: () => { const oldURL = 'http://x/' + past.pop(); changed({ oldURL }); } },
  window: { addEventListener: (_: string, f: typeof changed) => { changed = f; } },
});
const { backTo, openSection, rememberSection } = await import('./navHistory.ts');
const go = (page: string) => { loc.hash = '/' + page; };

test('Library on a game page opened from Home leads to the library, not back to Home', () => {
  go('game/tmuf');
  backTo('#/library', () => go('library'));
  assert.equal(loc.hash, '#/library');
});

test('opened from the library, the same button is one step back', () => {
  go('game/tmnf');
  const n = past.length;
  backTo('#/library', () => go('library'));
  assert.equal(loc.hash, '#/library');
  assert.equal(past.length, n - 1);
});

test('the sidebar opens a section where it was left, and at its start when nothing is remembered', () => {
  rememberSection('maps', '#/maps/tmuf');
  openSection('maps', 'home', () => go('maps'));
  assert.equal(loc.hash, '#/maps/tmuf');
  openSection('skins', 'maps', () => go('skins'));
  assert.equal(loc.hash, '#/skins');
});
