// The StarForce ESWC folder (same rules as src-tauri/src/fsx.rs). "Program Files (x86)\TrackMania Nations ESWC"
// is where Nadeo's StarForce-protected original installs: nothing inside it is opened or listed, except the
// files named in src-tauri/data/eswc-no-starforce.json, which may be read and hashed. When every file of
// one listed variant matches (a copy without StarForce), the folder is a normal ESWC folder.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const okName = (n) => typeof n === 'string' && n !== '' && !/[\\/:]/.test(n) && n.replace(/[. ]+$/, '') === n && n.replace(/[. ]+$/, '').toLowerCase() !== 'dinput8.dll';
const okHash = (h) => typeof h === 'string' && /^[0-9a-f]{64}$/i.test(h);

/** Variants whose every file is a plain name (never dinput8.dll) with a full SHA-256. */
export function parseAllowlist(json) {
  const vs = Array.isArray(json?.variants) ? json.variants : [];
  return vs.filter((v) => v && typeof v.name === 'string' && v.files && Object.keys(v.files).length > 0 && Object.entries(v.files).every(([n, h]) => okName(n) && okHash(h)));
}

export const ALLOWLIST = parseAllowlist(JSON.parse(fs.readFileSync(new URL('../src-tauri/data/eswc-no-starforce.json', import.meta.url), 'utf8')));

/** One identification file: a regular file (no link), at most 64 MB. */
export function readIdent(p) {
  try {
    const st = fs.lstatSync(p);
    if (!st.isFile() || st.size > 64 * 1024 * 1024) return null;
    return fs.readFileSync(p);
  } catch {
    return null;
  }
}

/** The allowlisted variant in `dir` (its name), or null. Reads only the named files, each once, through `read`. */
export function identify(dir, allow = ALLOWLIST, read = readIdent) {
  const hashes = new Map();
  for (const v of allow) {
    let all = true;
    for (const [name, want] of Object.entries(v.files)) {
      if (!okName(name)) { all = false; break; }
      const key = name.toLowerCase();
      if (!hashes.has(key)) {
        const b = read(path.join(dir, name));
        hashes.set(key, b ? crypto.createHash('sha256').update(b).digest('hex') : null);
      }
      if (hashes.get(key) !== want.toLowerCase()) { all = false; break; }
    }
    if (all) return v.name;
  }
  return null;
}

/** Lexical form Windows uses for the same file: no `\\?\` / `\\.\` prefix, `.`/`..` resolved, trailing dots and
 * spaces of each component dropped, lower case. */
export function canon(p) {
  let s = String(p).replace(/\//g, '\\');
  s = s.replace(/^\\\\[?.]\\UNC\\/i, '\\\\').replace(/^\\\\[?.]\\/, '').replace(/^\\\?\?\\/, '');
  // The administrative share of this machine: \\localhost\c$\x, \\127.0.0.1\c$\x, \\<computer>\c$\x.
  const m = /^\\\\([^\\]+)\\([a-z])\$(\\|$)/i.exec(s);
  const me = (process.env.COMPUTERNAME || '').toLowerCase();
  if (m && (['localhost', '127.0.0.1', '::1', '[::1]'].includes(m[1].toLowerCase()) || (me && m[1].toLowerCase() === me))) {
    s = `${m[2]}:\\${s.slice(m[0].length)}`;
  }
  s = s.split('\\').map((c) => (c === '.' || c === '..' ? c : c.replace(/[. ]+$/, ''))).join('\\');
  return path.resolve(s).toLowerCase().replace(/[\\/]+$/, '');
}

/** Is `p` the folder `dir` or inside it (lexically, see `canon`)? */
export function isInside(p, dir) {
  const a = canon(p);
  const d = canon(dir);
  return a === d || a.startsWith(d + path.sep);
}

/** Does `p` reach into `dir`, as written or through a junction, link, subst drive or 8.3 name? Walks from the
 * root down and resolves each existing part before looking at the next, so nothing inside `dir` is resolved. */
export function reaches(p, dir, realpath = (x) => fs.realpathSync.native(x)) {
  if (isInside(p, dir)) return true;
  const parts = canon(p).split(path.sep);
  let acc = '';
  for (let i = 0; i < parts.length; i++) {
    acc = i === 0 ? parts[0] + path.sep : path.join(acc, parts[i]);
    let real;
    try { real = realpath(acc); } catch { return false; }
    if (isInside(real, dir)) return true;
    acc = real;
  }
  return false;
}

/** A guard for the protected folder: `check(p)` throws for a path in it unless the folder holds a known copy. */
export function makeGuard(protectedDir, allow = ALLOWLIST, read = readIdent) {
  let cleared;
  const isCleared = () => (cleared ??= fs.existsSync(protectedDir) && identify(protectedDir, allow, read) !== null);
  return {
    isCleared,
    check(p) {
      if (reaches(p, protectedDir) && !isCleared()) throw new Error('refusing to touch the protected ESWC folder: ' + p);
      return p;
    },
  };
}

/** Section names of a PE image from its first bytes (null when it is no PE). */
export function peSections(head) {
  const b = Buffer.from(head);
  if (b.length < 0x40 || b.toString('latin1', 0, 2) !== 'MZ') return null;
  const pe = b.readUInt32LE(0x3c);
  if (pe + 24 > b.length || b.toString('latin1', pe, pe + 4) !== 'PE\0\0') return null;
  const n = Math.min(b.readUInt16LE(pe + 6), 96);
  const table = pe + 24 + b.readUInt16LE(pe + 20);
  const out = [];
  for (let i = 0; i < n; i++) {
    const o = table + 40 * i;
    if (o + 8 > b.length) return null;
    out.push(b.toString('latin1', o, o + 8).replace(/\0+$/, ''));
  }
  return out;
}

/** StarForce-protected: a `.sforce*` section (`.brick` alone proves nothing). */
export const starforceSections = (s) => Array.isArray(s) && s.some((x) => x.toLowerCase().startsWith('.sforce'));

/** Is this exe StarForce-protected? Reads only its first 4 KiB (the PE header). */
export function starforceExe(p) {
  let fd;
  try {
    fd = fs.openSync(p, 'r');
    const buf = Buffer.alloc(4096);
    const n = fs.readSync(fd, buf, 0, 4096, 0);
    return starforceSections(peSections(buf.subarray(0, n)));
  } catch {
    return false;
  } finally {
    if (fd !== undefined) fs.closeSync(fd);
  }
}
