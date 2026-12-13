// node --test scanner/eswc-guard.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { ALLOWLIST, identify, makeGuard, parseAllowlist, peSections, readIdent, starforceExe, starforceSections } from './eswc-guard.mjs';

const sha = (b) => crypto.createHash('sha256').update(b).digest('hex');
const EXE = Buffer.from('MZ ESWC 1.80 without StarForce');
const LAUNCHER = Buffer.from('MZ Nadeo launcher');
const allow = [{ name: 'test build', files: { 'TmNationsESWC.exe': sha(EXE), 'TmNationsESWCLauncher.exe': sha(LAUNCHER) } }];

/** <tmp>\Program Files (x86)\TrackMania Nations ESWC with the game exe `exe`, StarForce's tmn.exe/tmn.dll and data. */
function fakeEswc(exe) {
  const t = fs.mkdtempSync(path.join(os.tmpdir(), 'eswc-guard-'));
  const root = path.join(t, 'Program Files (x86)', 'TrackMania Nations ESWC');
  fs.mkdirSync(path.join(root, 'GameData'), { recursive: true });
  for (const [n, b] of [['TmNationsESWC.exe', exe], ['TmNationsESWCLauncher.exe', LAUNCHER], ['tmn.exe', 'MZ StarForce setup'], ['tmn.dll', 'MZ protect.dll'], ['GameData/a.txt', 'data']]) {
    fs.writeFileSync(path.join(root, n), b);
  }
  return { t, root };
}

test('the shared allowlist never identifies by StarForce files', () => {
  assert.ok(ALLOWLIST.length > 0);
  for (const v of ALLOWLIST) {
    const names = Object.keys(v.files).map((n) => n.toLowerCase());
    assert.ok(!names.some((n) => ['tmn.exe', 'tmn.dll', 'tmn.dat'].includes(n)), v.name);
    assert.ok(names.includes('tmnationseswc.exe'), 'the exe the hub starts is always checked');
  }
  const bad = parseAllowlist({ variants: [{ name: 'a', files: { 'dinput8.dll': '0'.repeat(64) } }, { name: 'b', files: { 'x/TmNationsESWC.exe': '0'.repeat(64) } }, { name: 'c', files: { 'TmNationsESWC.exe': 'abc' } }, { name: 'd', files: {} }] });
  assert.deepEqual(bad, []);
});

test('identification reads only the named files', () => {
  const { t, root } = fakeEswc(EXE);
  const seen = [];
  const rec = (p) => { seen.push(path.basename(p)); return readIdent(p); };
  const two = [{ name: 'other', files: { 'TmNationsESWC.exe': sha('MZ other') } }, ...allow];
  assert.equal(identify(root, two, rec), 'test build');
  assert.deepEqual(seen.sort(), ['TmNationsESWC.exe', 'TmNationsESWCLauncher.exe']);
  fs.rmSync(t, { recursive: true, force: true });
});

test('a known copy in the protected folder is scanned, anything else is refused', () => {
  const ok = fakeEswc(EXE);
  const g = makeGuard(ok.root, allow);
  assert.equal(g.isCleared(), true);
  assert.equal(g.check(path.join(ok.root, 'GameData', 'a.txt')), path.join(ok.root, 'GameData', 'a.txt'));

  const sf = fakeEswc(Buffer.from('MZ .sforce3 StarForce original'));
  const reads = [];
  const h = makeGuard(sf.root, allow, (p) => { reads.push(path.basename(p)); return readIdent(p); });
  assert.equal(h.isCleared(), false);
  assert.deepEqual(reads, ['TmNationsESWC.exe'], 'a mismatch stops at the first file');
  const parent = path.dirname(sf.root);
  for (const p of [
    sf.root,
    path.join(sf.root, 'TmNationsESWC.exe'),
    `\\\\?\\${sf.root}\\TmNationsESWC.exe`,
    `${sf.root}.\\GameData\\a.txt`,
    `${sf.root} \\x`,
    path.join(parent, 'Other', '..', 'TrackMania Nations ESWC', 'a'),
    path.join(parent, 'TRACKMANIA NATIONS ESWC', 'GameData'),
    // The administrative share of this machine.
    `\\\\localhost\\${sf.root[0]}$${sf.root.slice(2)}\\GameData\\a.txt`,
    `\\\\127.0.0.1\\${sf.root[0].toLowerCase()}$${sf.root.slice(2)}`,
    `\\\\?\\UNC\\localhost\\${sf.root[0]}$${sf.root.slice(2)}\\x`,
  ]) {
    assert.throws(() => h.check(p), /protected ESWC folder/, p);
  }
  assert.doesNotThrow(() => h.check(path.join(parent, 'TrackMania Nations ESWC Fan', 'x')));
  // A junction pointing at the folder.
  if (process.platform === 'win32') {
    const j = path.join(sf.t, 'j');
    let made = false;
    try { execFileSync('cmd', ['/c', 'mklink', '/J', j, sf.root], { stdio: 'ignore' }); made = true; } catch {}
    if (made) {
      assert.throws(() => h.check(path.join(j, 'TmNationsESWC.exe')), /protected ESWC folder/);
      fs.rmdirSync(j);
    }
  }
  fs.rmSync(ok.t, { recursive: true, force: true });
  fs.rmSync(sf.t, { recursive: true, force: true });
});

/** A minimal PE image with these section names (header only). */
function pe(sections) {
  const b = Buffer.alloc(8192);
  b.write('MZ', 0, 'latin1');
  b.writeUInt32LE(0x80, 0x3c);
  b.write('PE\0\0', 0x80, 'latin1');
  b.writeUInt16LE(0x14c, 0x84);
  b.writeUInt16LE(sections.length, 0x86);
  b.writeUInt16LE(0xe0, 0x94);
  sections.forEach((s, i) => b.write(s.slice(0, 8), 0x80 + 24 + 0xe0 + 40 * i, 'latin1'));
  return b;
}

test('a StarForce exe is found by its PE sections', () => {
  const sf = ['.sforce3', '.RDATA', '.sforce3', '.idata', '.brick', '.rsrc', '.start', '.brick'];
  const patched = ['.text', '.rdata', '.data', '.rsrc'];
  assert.deepEqual(peSections(pe(sf)), sf);
  assert.equal(starforceSections(sf), true);
  assert.equal(starforceSections(patched), false);
  assert.equal(starforceSections(['.text', '.brick']), false);
  assert.equal(peSections(Buffer.from('MZ short')), null);
  const t = fs.mkdtempSync(path.join(os.tmpdir(), 'eswc-pe-'));
  fs.writeFileSync(path.join(t, 'a.exe'), Buffer.concat([pe(sf), Buffer.alloc(1 << 20, 0x41)]));
  fs.writeFileSync(path.join(t, 'b.exe'), pe(patched));
  assert.equal(starforceExe(path.join(t, 'a.exe')), true);
  assert.equal(starforceExe(path.join(t, 'b.exe')), false);
  assert.equal(starforceExe(path.join(t, 'missing.exe')), false);
  fs.rmSync(t, { recursive: true, force: true });
});
