//! Guarded file system access. Every read, list and write of the scanner, the mod installer
//! and the map router goes through here.
//!
//! Hard rules (same as scanner/scan.mjs):
//! - "Program Files (x86)\TrackMania Nations ESWC" is where Nadeo's StarForce-protected original
//!   installs. Nothing inside it is opened, listed, written or started, with one exception: the
//!   files named in `data/eswc-no-starforce.json` (the game exe and its Nadeo launcher) may be read
//!   and hashed. When all files of one listed variant match (a copy without StarForce, e.g. the 1.80
//!   unofficial patch), the folder is a normal ESWC folder; otherwise it stays blocked. tmn.exe and
//!   tmn.dll are StarForce's own files (the same in the original), so they never identify anything.
//! - No file named dinput8.dll is ever read, written, hashed or listed into results.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

pub fn eswc_protected_dir() -> PathBuf {
    crate::platform::program_files_x86().join("TrackMania Nations ESWC")
}

/// Lexical normalisation: lower case, one separator, `.`/`..` resolved. No disk access.
pub fn norm(p: &Path) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut prefix = String::new();
    for c in p.components() {
        match c {
            Component::Prefix(x) => prefix = x.as_os_str().to_string_lossy().to_lowercase().replace('/', "\\"),
            Component::RootDir => {}
            Component::CurDir => {}
            Component::ParentDir => {
                parts.pop();
            }
            Component::Normal(s) => parts.push(s.to_string_lossy().to_lowercase()),
        }
    }
    format!("{prefix}\\{}", parts.join("\\"))
}

pub fn is_inside(child: &Path, dir: &Path) -> bool {
    let c = norm(child);
    let d = norm(dir);
    c == d || c.starts_with(&(d.clone() + "\\"))
}

pub fn is_dinput8(p: &Path) -> bool {
    p.file_name().map(|n| n.to_string_lossy().trim_end_matches(['.', ' ']).eq_ignore_ascii_case("dinput8.dll")).unwrap_or(false)
}

#[cfg(windows)]
fn strip_prefix_ci<'a>(s: &'a str, pre: &str) -> Option<&'a str> {
    (s.len() >= pre.len() && s.is_char_boundary(pre.len()) && s[..pre.len()].eq_ignore_ascii_case(pre)).then(|| &s[pre.len()..])
}

/// Lexical clean-up of the forms Windows accepts for the same file: `\\?\` / `\\.\` / `\??\`
/// prefixes, `\\?\UNC\`, the administrative share of this machine (`\\localhost\C$\`,
/// `\\127.0.0.1\c$`, `\\<computer>\c$`), forward slashes, and trailing dots and spaces of each
/// component (Win32 drops them, so `dinput8.dll.` is `dinput8.dll`). No disk access.
#[cfg(windows)]
pub fn clean(p: &Path) -> PathBuf {
    let mut s = p.to_string_lossy().replace('/', "\\");
    for pre in [r"\\?\UNC\", r"\\.\UNC\", r"\??\UNC\"] {
        if let Some(rest) = strip_prefix_ci(&s, pre) {
            s = format!(r"\\{rest}");
        }
    }
    for pre in [r"\\?\", r"\\.\", r"\??\"] {
        if let Some(rest) = strip_prefix_ci(&s, pre) {
            s = rest.to_string();
        }
    }
    if let Some(rest) = s.strip_prefix(r"\\") {
        let mut it = rest.splitn(3, '\\');
        let (host, share, tail) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
        let me = std::env::var("COMPUTERNAME").unwrap_or_default();
        let local = ["localhost", "127.0.0.1", "::1", "[::1]", "0:0:0:0:0:0:0:1"].iter().any(|h| host.eq_ignore_ascii_case(h)) || (!me.is_empty() && host.eq_ignore_ascii_case(&me));
        let sb = share.as_bytes();
        if local && sb.len() == 2 && sb[0].is_ascii_alphabetic() && sb[1] == b'$' {
            s = format!(r"{}:\{tail}", sb[0] as char);
        }
    }
    let parts: Vec<&str> = s.split('\\').map(|c| if c == "." || c == ".." { c } else { c.trim_end_matches(['.', ' ']) }).collect();
    PathBuf::from(parts.join("\\"))
}

/// Linux: Windows-style separators from data (`GameData\Skins`) become `/`; nothing else
/// changes (no drive letters or UNC forms; trailing dots are real names there, the dinput8 check
/// trims them itself).
#[cfg(not(windows))]
pub fn clean(p: &Path) -> PathBuf {
    PathBuf::from(p.to_string_lossy().replace('\\', "/"))
}

/// A colon after the drive letter means an alternate data stream (`file:stream`).
pub fn has_ads(clean_path: &Path) -> bool {
    let s = clean_path.to_string_lossy();
    let b = s.as_bytes();
    let rest = if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' { &s[2..] } else { &s[..] };
    rest.contains(':')
}

/// `.`/`..` resolved lexically (as Win32 does), prefix and root kept.
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The real path: the existing part resolved by the file system (junctions, symlinks, subst
/// drives and 8.3 short names; std's canonicalize uses GetFinalPathNameByHandle), plus the
/// components that do not exist yet. None when nothing of it exists or it is blocked.
pub fn resolve(p: &Path) -> Option<PathBuf> {
    match walk(&lexical(&clean(p))) {
        Walk::Real(r) => Some(r),
        Walk::Blocked | Walk::Nothing => None,
    }
}

/// canonicalize with a short-lived cache (scans check thousands of paths under the same
/// folders). None = does not exist; Some(None) = exists but cannot be resolved.
fn canonical_cached(p: &Path) -> Option<Option<PathBuf>> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: std::sync::OnceLock<Mutex<HashMap<String, (Instant, Option<Option<PathBuf>>)>>> = std::sync::OnceLock::new();
    const TTL: Duration = Duration::from_secs(10);
    let key = norm(p);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((t, v)) = cache.lock().unwrap().get(&key) {
        if t.elapsed() < TTL {
            return v.clone();
        }
    }
    let v = std::fs::symlink_metadata(p).ok().map(|_| std::fs::canonicalize(p).ok());
    let mut c = cache.lock().unwrap();
    if c.len() > 20_000 {
        c.clear();
    }
    c.insert(key, (Instant::now(), v.clone()));
    v
}

enum Walk {
    Real(PathBuf),
    Blocked,
    Nothing,
}

/// Resolves a path from the root down, one component at a time: each existing prefix is
/// canonicalised and checked before the next component is looked at, so nothing below a path
/// that resolves into the protected folder is ever opened or even stat'ed.
fn walk(lex: &Path) -> Walk {
    let comps: Vec<Component> = lex.components().collect();
    let mut acc = PathBuf::new();
    let mut real: Option<PathBuf> = None;
    let mut any = false;
    for (i, c) in comps.iter().enumerate() {
        acc.push(c.as_os_str());
        if matches!(c, Component::Prefix(_) | Component::RootDir) {
            continue;
        }
        let cand = match &real {
            Some(r) => clean(&r.join(c.as_os_str())),
            None => clean(&acc),
        };
        if lexical_blocked(&cand) {
            return Walk::Blocked;
        }
        if let Some(canon) = canonical_cached(&acc) {
            let Some(canon) = canon else { return Walk::Nothing };
            let r = clean(&canon);
            if lexical_blocked(&r) {
                return Walk::Blocked;
            }
            real = Some(r);
            any = true;
        } else {
            // The rest does not exist yet: append it as written.
            let mut r = cand;
            for rest in &comps[i + 1..] {
                r.push(rest.as_os_str());
            }
            let r = clean(&r);
            if lexical_blocked(&r) {
                return Walk::Blocked;
            }
            return if any { Walk::Real(r) } else { Walk::Nothing };
        }
    }
    match real {
        Some(r) => Walk::Real(r),
        None => Walk::Nothing,
    }
}

/// The protected ESWC folder, as written and with Program Files (x86) resolved by the file
/// system (the folder itself is never opened for this).
fn protected_dirs() -> &'static [String] {
    static DIRS: OnceLock<Vec<String>> = OnceLock::new();
    DIRS.get_or_init(|| {
        let d = eswc_protected_dir();
        let mut v = vec![norm(&clean(&d))];
        if let Ok(pf) = std::fs::canonicalize(crate::platform::program_files_x86()) {
            let n = norm(&clean(&pf.join("TrackMania Nations ESWC")));
            if !v.contains(&n) {
                v.push(n);
            }
        }
        v
    })
}

fn lexical_blocked(clean_path: &Path) -> bool {
    if is_dinput8(clean_path) {
        return true;
    }
    match protected_roots(clean_path) {
        None => false,
        // Inside, but no folder to identify (odd `..` spellings): blocked.
        Some(roots) => roots.is_empty() || !roots.iter().all(|r| cleared(r)),
    }
}

/// Is `normed` (a `norm` string) the protected folder or inside it?
fn in_protected(normed: &str) -> bool {
    let hit = |d: &String| normed == d || normed.starts_with(&format!("{d}\\"));
    protected_dirs().iter().any(hit) || test_dirs().iter().any(hit) || other_os_protected(normed)
}

/// The protected folders a cleaned path is or lies in, as paths spelled like the input (shortest
/// first); None when it is not in one. Lexical only: no disk access.
fn protected_roots(clean_path: &Path) -> Option<Vec<PathBuf>> {
    if !in_protected(&norm(clean_path)) {
        return None;
    }
    let anc: Vec<&Path> = clean_path.ancestors().collect();
    let mut out: Vec<PathBuf> = Vec::new();
    for a in anc.into_iter().rev() {
        let n = norm(a);
        let root = protected_dirs().contains(&n) || test_dirs().contains(&n) || other_os_root(&n);
        if root && !out.iter().any(|o| norm(o) == n) {
            out.push(a.to_path_buf());
        }
    }
    Some(out)
}

/// Linux (and WSL, where /mnt/c is the Windows drive): the StarForce folder under any
/// "Program Files (x86)", wherever it is mounted or inside whichever prefix.
#[cfg(not(windows))]
fn other_os_protected(normed: &str) -> bool {
    let n = normed.replace('/', r"\");
    let key = r"\program files (x86)\trackmania nations eswc";
    n.match_indices(key).any(|(i, _)| matches!(n[i + key.len()..].chars().next(), None | Some('\\')))
}

#[cfg(not(windows))]
fn other_os_root(normed: &str) -> bool {
    normed.replace('/', r"\").ends_with(r"\program files (x86)\trackmania nations eswc")
}

#[cfg(windows)]
fn other_os_protected(_normed: &str) -> bool {
    false
}

#[cfg(windows)]
fn other_os_root(_normed: &str) -> bool {
    false
}

// ------------------------------------------------------------------ ESWC copies without StarForce

/// One build without StarForce: file name in the folder -> SHA-256 (lower-case hex).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Variant {
    pub name: String,
    pub files: std::collections::BTreeMap<String, String>,
}

#[derive(serde::Deserialize)]
struct AllowFile {
    variants: Vec<Variant>,
}

/// The allowlist, `data/eswc-no-starforce.json` (scanner/scan.mjs reads the same file).
pub fn eswc_allowlist() -> &'static [Variant] {
    static V: OnceLock<Vec<Variant>> = OnceLock::new();
    V.get_or_init(|| parse_allowlist(include_str!("../data/eswc-no-starforce.json")))
}

/// Variants whose every file name is a plain name in the folder (never a dinput8.dll) with a full hash.
fn parse_allowlist(json: &str) -> Vec<Variant> {
    let f: AllowFile = serde_json::from_str(json).expect("eswc-no-starforce.json");
    f.variants.into_iter().filter(|v| !v.files.is_empty() && v.files.iter().all(|(n, h)| ident_name_ok(n) && h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))).collect()
}

fn ident_name_ok(n: &str) -> bool {
    !n.is_empty() && !n.contains(['/', '\\', ':']) && n.trim_end_matches(['.', ' ']) == n && !is_dinput8(Path::new(n))
}

/// The files identification reads (union of all variants), as named in the allowlist.
fn ident_names(allow: &[Variant]) -> Vec<String> {
    let mut v: Vec<String> = allow.iter().flat_map(|x| x.files.keys().cloned()).filter(|n| ident_name_ok(n)).collect();
    v.sort_by_key(|n| n.to_lowercase());
    v.dedup_by_key(|n| n.to_lowercase());
    v
}

/// Reads one identification file: a regular file (no link or junction), at most 64 MB.
fn read_ident(p: &Path) -> Option<Vec<u8>> {
    open_ident(p, false).map(|(_, b)| b)
}

const IDENT_MAX: u64 = 64 << 20;

/// Opens one identification file without following a link (Windows: the reparse point itself, Unix:
/// O_NOFOLLOW, and O_NONBLOCK so a FIFO cannot hang), checks on the open handle that it is a regular file
/// of at most 64 MB and reads at most that. `exclusive`: others may only read it while the handle is open
/// (Windows), so the file cannot be replaced or deleted before a start.
fn open_ident(p: &Path, exclusive: bool) -> Option<(std::fs::File, Vec<u8>)> {
    use std::io::Read;
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        o.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
        o.share_mode(if exclusive { 1 } else { 7 });
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let _ = exclusive;
        o.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let f = o.open(p).ok()?;
    let m = f.metadata().ok()?;
    if !m.is_file() || m.len() > IDENT_MAX {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return None;
        }
    }
    let mut b = Vec::with_capacity(m.len() as usize);
    (&f).take(IDENT_MAX + 1).read_to_end(&mut b).ok()?;
    if b.len() as u64 > IDENT_MAX {
        return None;
    }
    Some((f, b))
}

fn sha256_hex(b: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// The allowlisted variant the folder holds, None when there is none. Reads only the files the
/// allowlist names (each once, through `read`), nothing else in the folder.
pub fn identify_with(dir: &Path, allow: &[Variant], read: &mut dyn FnMut(&Path) -> Option<Vec<u8>>) -> Option<String> {
    let mut hashes: HashMap<String, Option<String>> = HashMap::new();
    'variant: for v in allow {
        for (name, want) in &v.files {
            if !ident_name_ok(name) {
                continue 'variant;
            }
            let got = hashes.entry(name.to_lowercase()).or_insert_with(|| read(&dir.join(name)).map(|b| sha256_hex(&b)));
            if !got.as_deref().is_some_and(|g| g.eq_ignore_ascii_case(want)) {
                continue 'variant;
            }
        }
        return Some(v.name.clone());
    }
    None
}

struct Ident {
    at: Instant,
    ok: bool,
}

/// Tests run side by side in one process: a start checked in one would empty the cache another one looks at.
#[cfg(test)]
fn ident_cache() -> &'static Mutex<HashMap<String, Ident>> {
    thread_local!(static C: &'static Mutex<HashMap<String, Ident>> = Box::leak(Box::default()));
    C.with(|c| *c)
}

#[cfg(not(test))]
fn ident_cache() -> &'static Mutex<HashMap<String, Ident>> {
    static C: OnceLock<Mutex<HashMap<String, Ident>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Is this protected folder an allowlisted copy without StarForce? Cached for 5 s, then the files are
/// hashed again (about 30 ms; size and time are not trusted). A start always checks fresh (`start_ok`).
fn cleared(root: &Path) -> bool {
    let allow = allowlist_now();
    if allow.is_empty() {
        return false;
    }
    let ttl = ident_ttl();
    let key = format!("{:p}|{}", allow.as_ptr(), norm(root));
    let mut cache = ident_cache().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = cache.get(&key) {
        if e.at.elapsed() < ttl {
            return e.ok;
        }
    }
    let ok = identify_with(root, allow, &mut read_ident).is_some();
    cache.insert(key, Ident { at: Instant::now(), ok });
    ok
}

fn forget_identification() {
    ident_cache().lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Holds the files a start was checked against (Windows: open without write or delete sharing, so they
/// cannot be swapped before the process starts). Keep it until the spawn returned.
pub struct StartGuard {
    _held: Vec<std::fs::File>,
}

/// The one check before any program is started. Refused: a blocked path, a StarForce exe (PE sections),
/// and inside the protected ESWC folder anything but the exes of the variant that matches right now
/// (identified again from the files, not from the cache), directly in the folder. So StarForce's tmn.exe
/// in an identified copy never starts.
pub fn start_ok(exe: &Path) -> Result<StartGuard, String> {
    forget_identification();
    let refuse = || Err(format!("Refusing to start {}", exe.display()));
    if blocked(exe) {
        return refuse();
    }
    let real = resolve(exe).unwrap_or_else(|| clean(exe));
    let mut held = Vec::new();
    if let Some(roots) = protected_roots(&real) {
        let Some(root) = roots.last() else { return refuse() };
        let (Some(parent), Some(name)) = (real.parent(), real.file_name().map(|n| n.to_string_lossy().into_owned())) else { return refuse() };
        if norm(parent) != norm(root) {
            return refuse();
        }
        let allow = allowlist_now();
        let mut read = |p: &Path| {
            let (f, b) = open_ident(p, true)?;
            held.push(f);
            Some(b)
        };
        let Some(v) = identify_with(root, allow, &mut read) else { return refuse() };
        let listed = allow.iter().find(|x| x.name == v).is_some_and(|x| x.files.keys().any(|k| k.eq_ignore_ascii_case(&name)));
        if !listed {
            return refuse();
        }
    }
    if starforce_exe(exe) {
        return Err(STARFORCE_MSG.into());
    }
    Ok(StartGuard { _held: held })
}

/// `start_ok` for every program-like part of a command: the program and any argument that names an
/// `.exe` (Wine and umu get the game exe as their first argument).
pub fn start_ok_all<'a>(parts: impl IntoIterator<Item = &'a str>) -> Result<Vec<StartGuard>, String> {
    let mut v = Vec::new();
    for (i, p) in parts.into_iter().enumerate() {
        if i == 0 || p.to_ascii_lowercase().trim_end_matches(['"', ' ', '.']).ends_with(".exe") {
            v.push(start_ok(Path::new(p.trim_matches('"')))?);
        }
    }
    Ok(v)
}

// ------------------------------------------------------------------ StarForce anywhere else

/// Refusal for a StarForce copy (start, mods, copies).
pub const STARFORCE_MSG: &str = "This is a version with StarForce copy protection; the hub doesn't start or change it.";

/// Game exes looked at in a folder for StarForce (all TrackMania exes the scan knows).
pub const STARFORCE_EXES: [&str; 6] = ["TmNationsESWC.exe", "TmSunrise.exe", "TmOriginal.exe", "TmForever.exe", "TrackMania.exe", "TmUnited.exe"];

/// Section names of a PE image from its first bytes (the header, at most 4 KiB is read by callers).
pub fn pe_sections(head: &[u8]) -> Option<Vec<String>> {
    let u16_at = |o: usize| head.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32_at = |o: usize| head.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if !head.starts_with(b"MZ") {
        return None;
    }
    let pe = u32_at(0x3c)?;
    if head.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let n = u16_at(pe + 6)?;
    let table = pe + 24 + u16_at(pe + 20)?;
    let mut out = Vec::new();
    for i in 0..n.min(96) {
        let raw = head.get(table + 40 * i..table + 40 * i + 8)?;
        out.push(String::from_utf8_lossy(raw).trim_end_matches('\0').to_string());
    }
    Some(out)
}

/// A StarForce-protected image: a `.sforce*` section (StarForce 3 also adds `.brick` sections, which
/// alone prove nothing).
pub fn starforce_sections(sections: &[String]) -> bool {
    sections.iter().any(|s| s.to_ascii_lowercase().starts_with(".sforce"))
}

/// Is this exe StarForce-protected? Reads only its first 4 KiB (the PE header). A blocked path counts.
pub fn starforce_exe(exe: &Path) -> bool {
    if blocked(exe) {
        return true;
    }
    read_bytes_prefix(exe, 4096).and_then(|h| pe_sections(&h)).is_some_and(|s| starforce_sections(&s))
}

/// A game folder with a StarForce-protected game exe (or the blocked StarForce folder itself).
pub fn starforce_dir(dir: &Path) -> bool {
    blocked(dir) || STARFORCE_EXES.iter().any(|n| is_file(&dir.join(n)) && starforce_exe(&dir.join(n)))
}

/// `blocked`, with the identification of the protected folder done again from the files (before a
/// game is started).
pub fn blocked_fresh(p: &Path) -> bool {
    forget_identification();
    blocked(p)
}

/// Is the protected ESWC folder an allowlisted copy without StarForce (a normal ESWC folder)?
pub fn eswc_protected_cleared() -> bool {
    eswc_protected_exists() && !blocked(&eswc_protected_dir())
}

#[cfg(not(test))]
fn allowlist_now() -> &'static [Variant] {
    eswc_allowlist()
}

#[cfg(not(test))]
fn test_dirs() -> Vec<String> {
    Vec::new()
}

#[cfg(not(test))]
fn ident_ttl() -> Duration {
    Duration::from_secs(5)
}

#[cfg(test)]
thread_local! {
    /// Tests: extra folders treated like the protected one, and the allowlist they use (this thread only).
    static TEST_ESWC: std::cell::RefCell<Option<(Vec<String>, &'static [Variant])>> = const { std::cell::RefCell::new(None) };
    /// Tests: cache window (0 unless a test sets the real one).
    static TEST_TTL: std::cell::Cell<Duration> = const { std::cell::Cell::new(Duration::ZERO) };
}

#[cfg(test)]
fn ident_ttl() -> Duration {
    if test_dirs().is_empty() {
        Duration::from_secs(5)
    } else {
        TEST_TTL.with(|t| t.get())
    }
}

/// Tests: use the real 5 s cache window on this thread (until the `test_protect` guard drops).
#[cfg(test)]
pub fn test_real_ttl() {
    TEST_TTL.with(|t| t.set(Duration::from_secs(5)));
}

#[cfg(test)]
fn allowlist_now() -> &'static [Variant] {
    TEST_ESWC.with(|t| t.borrow().as_ref().map(|(_, a)| *a)).unwrap_or_else(eswc_allowlist)
}

#[cfg(test)]
fn test_dirs() -> Vec<String> {
    TEST_ESWC.with(|t| t.borrow().as_ref().map(|(d, _)| d.clone()).unwrap_or_default())
}

/// Tests: treat `dirs` like the protected ESWC folder with `allow` as the allowlist, on this thread,
/// until the returned guard is dropped.
#[cfg(test)]
pub fn test_protect(dirs: &[&Path], allow: Vec<Variant>) -> TestProtect {
    let allow: &'static [Variant] = Box::leak(allow.into_boxed_slice());
    let mut v: Vec<String> = Vec::new();
    for d in dirs {
        v.push(norm(&clean(d)));
        if let Ok(c) = std::fs::canonicalize(d) {
            v.push(norm(&clean(&c)));
        }
    }
    TEST_ESWC.with(|t| *t.borrow_mut() = Some((v, allow)));
    TestProtect
}

#[cfg(test)]
pub struct TestProtect;

#[cfg(test)]
impl Drop for TestProtect {
    fn drop(&mut self) {
        TEST_ESWC.with(|t| *t.borrow_mut() = None);
        TEST_TTL.with(|t| t.set(Duration::ZERO));
    }
}

/// Tests: a minimal PE image with these section names (header only, padded to 8 KiB).
#[cfg(test)]
pub fn test_pe(sections: &[&str]) -> Vec<u8> {
    let mut b = vec![0u8; 8192];
    b[0..2].copy_from_slice(b"MZ");
    b[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    b[0x80..0x84].copy_from_slice(b"PE\0\0");
    b[0x84..0x86].copy_from_slice(&0x14cu16.to_le_bytes());
    b[0x86..0x88].copy_from_slice(&(sections.len() as u16).to_le_bytes());
    b[0x94..0x96].copy_from_slice(&0xe0u16.to_le_bytes());
    let table = 0x80 + 24 + 0xe0;
    for (i, s) in sections.iter().enumerate() {
        let n = s.as_bytes();
        b[table + 40 * i..table + 40 * i + n.len().min(8)].copy_from_slice(&n[..n.len().min(8)]);
    }
    b
}

/// The section names of the StarForce exe in Program Files and of the 1.80 patch (read on my PC).
#[cfg(test)]
pub const SF_SECTIONS: [&str; 8] = [".sforce3", ".RDATA", ".sforce3", ".idata", ".brick", ".rsrc", ".start", ".brick"];
#[cfg(test)]
pub const PATCHED_SECTIONS: [&str; 4] = [".text", ".rdata", ".data", ".rsrc"];

#[cfg(test)]
pub fn test_variant(name: &str, files: &[(&str, &[u8])]) -> Variant {
    Variant { name: name.into(), files: files.iter().map(|(n, b)| (n.to_string(), sha256_hex(b))).collect() }
}

/// true when the path must not be touched at all. Checked on the cleaned path and, walking from
/// the root down, on what the file system resolves each part to, so short names, junctions,
/// symlinks, subst drives, `\\?\` and admin-share spellings and trailing dots cannot reach the
/// protected folder or a dinput8.dll. Alternate data streams are refused outright.
pub fn blocked(p: &Path) -> bool {
    let c = clean(p);
    if has_ads(&c) || lexical_blocked(&c) {
        return true;
    }
    matches!(walk(&lexical(&c)), Walk::Blocked)
}

pub fn check(p: &Path) -> Result<(), String> {
    if blocked(p) {
        Err(format!("refusing to touch {}", p.display()))
    } else {
        Ok(())
    }
}

/// Existence check of the protected folder itself (allowed whatever it holds).
pub fn eswc_protected_exists() -> bool {
    eswc_protected_dir().is_dir()
}

pub fn exists(p: &Path) -> bool {
    let p = &*crate::platform::ci(p);
    !blocked(p) && p.exists()
}

pub fn is_file(p: &Path) -> bool {
    let p = &*crate::platform::ci(p);
    !blocked(p) && p.is_file()
}

pub fn is_dir(p: &Path) -> bool {
    let p = &*crate::platform::ci(p);
    !blocked(p) && p.is_dir()
}

pub fn read_string(p: &Path) -> Option<String> {
    let p = &*crate::platform::ci(p);
    if blocked(p) {
        return None;
    }
    let bytes = std::fs::read(p).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn read_bytes_prefix(p: &Path, n: usize) -> Option<Vec<u8>> {
    let p = &*crate::platform::ci(p);
    use std::io::Read;
    if blocked(p) {
        return None;
    }
    let mut f = std::fs::File::open(p).ok()?;
    let mut buf = vec![0u8; n];
    let got = f.read(&mut buf).ok()?;
    buf.truncate(got);
    Some(buf)
}

pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_file: bool,
    /// From the folder listing itself (no extra file access on Windows).
    pub modified: Option<std::time::SystemTime>,
    /// Size in bytes, from the listing as well.
    pub len: u64,
}

/// Lists a folder. Blocked folders give nothing; blocked children (dinput8.dll, the protected
/// ESWC folder when listing Program Files) are left out.
pub fn list(dir: &Path) -> Vec<Entry> {
    let dir = &*crate::platform::ci(dir);
    if blocked(dir) {
        return Vec::new();
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    // The folder is resolved once; plain children are checked lexically under it (read_dir
    // gives long names), links and junctions get the full check.
    let real = resolve(dir).unwrap_or_else(|| clean(dir));
    let mut out = Vec::new();
    for e in rd.flatten() {
        let path = e.path();
        let Ok(ft) = e.file_type() else { continue };
        let bad = if ft.is_symlink() { blocked(&path) } else { lexical_blocked(&clean(&real.join(e.file_name()))) || lexical_blocked(&clean(&path)) };
        if bad {
            continue;
        }
        let md = e.metadata().ok();
        out.push(Entry {
            name: e.file_name().to_string_lossy().into_owned(),
            path,
            is_dir: ft.is_dir(),
            is_file: ft.is_file(),
            modified: md.as_ref().and_then(|m| m.modified().ok()),
            len: md.as_ref().map(|m| m.len()).unwrap_or(0),
        });
    }
    out
}

pub fn mtime(p: &Path) -> Option<SystemTime> {
    let p = &*crate::platform::ci(p);
    if blocked(p) {
        return None;
    }
    std::fs::metadata(p).ok()?.modified().ok()
}

pub fn mtime_iso(p: &Path) -> Option<String> {
    mtime(p).map(iso)
}

/// ISO 8601 UTC with milliseconds, like JavaScript's toISOString().
pub fn iso(t: SystemTime) -> String {
    let d = t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    iso_from_millis(d.as_millis() as i64)
}

pub fn iso_from_millis(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let millis = ms.rem_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

pub fn now_iso() -> String {
    iso(SystemTime::now())
}

static COUNTER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Unique timestamp for folder and file names: 20261110-153012-123-1 (UTC, milliseconds and a
/// per-run counter, so two backups in the same second never share a folder).
pub fn stamp() -> String {
    let s = now_iso();
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{}{}{}-{}{}{}-{}-{n}", &s[0..4], &s[5..7], &s[8..10], &s[11..13], &s[14..16], &s[17..19], &s[20..23])
}

/// Writes a file after the guard check, creating parent folders. Atomic: the data goes to a
/// temporary file next to it, which then replaces the target (MoveFileEx with replace), so a
/// crash never leaves a half-written profile or settings file.
pub fn write(p: &Path, data: &[u8]) -> Result<(), String> {
    let p = &*crate::platform::ci(p);
    check(p)?;
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = p.with_file_name(format!(".{name}.{}-{}.tmhub-tmp", std::process::id(), COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let r = (|| {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, p)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r.map_err(|e| format!("{}: {e}", p.display()))
}

/// Gives a file just extracted from a zip the executable bits its entry carries (`mode` is the
/// entry's `unix_mode()`). Only adds `x` bits the archive has: it never makes anything writable
/// or removes a permission, and entries without Unix info (made on Windows) stay as they are.
/// No effect on Windows.
pub fn apply_zip_mode(path: &Path, mode: Option<u32>) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let Some(add) = mode.map(|m| m & 0o111).filter(|m| *m != 0) else { return Ok(()) };
        let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let cur = meta.permissions().mode();
        if cur & add != add {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(cur | add)).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
    Ok(())
}

pub fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let from = &*crate::platform::ci(from);
    let to = &*crate::platform::ci(to);
    check(from)?;
    check(to)?;
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::copy(from, to).map(|_| ()).map_err(|e| format!("{} -> {}: {e}", from.display(), to.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_mode_runs_everywhere() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("tool");
        std::fs::write(&f, b"x").unwrap();
        apply_zip_mode(&f, Some(0o755)).unwrap();
        apply_zip_mode(&f, None).unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"x");
    }

    #[cfg(unix)]
    #[test]
    fn zip_mode_adds_only_the_archives_exec_bits() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let f = t.path().join("tool");
        std::fs::write(&f, b"x").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
        apply_zip_mode(&f, Some(0o100755)).unwrap();
        assert_eq!(mode(&f), 0o711, "x bits added, nothing else widened");
        let g = t.path().join("data");
        std::fs::write(&g, b"x").unwrap();
        std::fs::set_permissions(&g, std::fs::Permissions::from_mode(0o640)).unwrap();
        apply_zip_mode(&g, Some(0o100666)).unwrap();
        apply_zip_mode(&g, None).unwrap();
        assert_eq!(mode(&g), 0o640, "no exec bit in the archive: untouched");
    }

    #[test]
    fn iso_matches_js() {
        assert_eq!(iso_from_millis(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_from_millis(1_794_326_400_123), "2026-11-10T16:00:00.123Z");
    }

    #[cfg(windows)]
    #[test]
    fn protected_eswc_folder_is_blocked() {
        // Empty allowlist: blocked whatever this PC has in the folder.
        let _g = test_protect(&[], vec![]);
        let pf = crate::platform::program_files_x86();
        let inside = pf.join("TrackMania Nations ESWC").join("TmNationsESWC.exe");
        assert!(blocked(&inside));
        assert!(blocked(&pf.join("trackmania nations eswc")));
        assert!(blocked(&pf.join("Other").join("..").join("TrackMania Nations ESWC").join("x")));
        assert!(!blocked(&pf.join("TrackMania Nations ESWC Fan")));
        assert!(!blocked(&pf.join("TmNationsForever").join("TmForever.exe")));
        assert!(read_string(&inside).is_none());
        assert!(list(&pf.join("TrackMania Nations ESWC")).is_empty());
        assert!(write(&inside, b"x").is_err());
    }

    #[cfg(not(windows))]
    #[test]
    fn eswc_folder_blocked_on_linux_mounts_and_prefixes() {
        let _g = test_protect(&[], vec![]);
        assert!(blocked(Path::new("/mnt/c/Program Files (x86)/TrackMania Nations ESWC/TmNationsESWC.exe")));
        assert!(blocked(Path::new("/mnt/c/Program Files (x86)/TrackMania Nations ESWC")));
        assert!(blocked(Path::new("/home/u/.wine/drive_c/program files (x86)/trackmania nations eswc/x.dll")));
        assert!(!blocked(Path::new("/mnt/c/Program Files (x86)/TrackMania Nations ESWC Fan/x")));
        assert!(list(Path::new("/mnt/c/Program Files (x86)/TrackMania Nations ESWC")).is_empty());
        assert!(blocked(Path::new("/home/u/Games/TMNF/dinput8.dll")));
    }

    #[cfg(windows)]
    #[test]
    fn clean_handles_windows_spellings() {
        assert_eq!(clean(Path::new(r"\\?\C:\Program Files (x86)\x")), PathBuf::from(r"C:\Program Files (x86)\x"));
        assert_eq!(clean(Path::new(r"\\.\c:\a")), PathBuf::from(r"c:\a"));
        assert_eq!(clean(Path::new(r"\\localhost\C$\Games\a")), PathBuf::from(r"C:\Games\a"));
        assert_eq!(clean(Path::new(r"\\127.0.0.1\d$\x")), PathBuf::from(r"d:\x"));
        assert_eq!(clean(Path::new(r"\\?\UNC\server\share\x")), PathBuf::from(r"\\server\share\x"));
        assert_eq!(clean(Path::new(r"C:\Games\ESWC. \dinput8.dll. ")), PathBuf::from(r"C:\Games\ESWC\dinput8.dll"));
        assert_eq!(clean(Path::new("C:/a/../b")), PathBuf::from(r"C:\a\..\b"));
        assert!(has_ads(&clean(Path::new(r"C:\Games\dinput8.dll:stream"))));
        assert!(has_ads(&clean(Path::new(r"C:\Games\a.txt::$DATA"))));
        assert!(!has_ads(&clean(Path::new(r"C:\Games\a.txt"))));
    }

    #[cfg(windows)]
    #[test]
    fn protected_folder_spellings_are_blocked() {
        let _g = test_protect(&[], vec![]);
        let pf = crate::platform::program_files_x86();
        let pfs = pf.to_string_lossy().to_string();
        for p in [
            format!(r"\\?\{pfs}\TrackMania Nations ESWC\TmNationsESWC.exe"),
            format!(r"{pfs}\TrackMania Nations ESWC.\TmNationsESWC.exe"),
            format!(r"{pfs}\TrackMania Nations ESWC \x"),
            format!(r"\\localhost\{}$\{}\TrackMania Nations ESWC\x", &pfs[..1], &pfs[3..]),
            format!(r"{pfs}\TrackMania Nations ESWC\x.exe:evil"),
        ] {
            assert!(blocked(Path::new(&p)), "{p}");
        }
        // 8.3 short name of Program Files (x86), e.g. C:\PROGRA~2.
        if let Some(short) = short_name(&pf) {
            if short != pf {
                assert!(blocked(&short.join("TrackMania Nations ESWC").join("x")), "{}", short.display());
            }
        }
        // A junction pointing at Program Files (x86).
        let t = tempfile::tempdir().unwrap();
        let j = t.path().join("pf");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&j).arg(&pf).output().map(|o| o.status.success()).unwrap_or(false);
        if made {
            assert!(blocked(&j.join("TrackMania Nations ESWC").join("TmNationsESWC.exe")));
            assert!(!blocked(&j.join("TmNationsForever")));
            let _ = std::fs::remove_dir(&j);
        }
    }

    #[cfg(windows)]
    fn short_name(p: &Path) -> Option<PathBuf> {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let wide: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut buf = vec![0u16; 1024];
        let n = unsafe { windows_sys::Win32::Storage::FileSystem::GetShortPathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
        (n > 0 && n < buf.len()).then(|| PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])))
    }

    #[test]
    fn dinput8_variants_and_links() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("game");
        std::fs::create_dir_all(&d).unwrap();
        for n in ["dinput8.dll.", "dinput8.dll ", "DINPUT8.DLL::$DATA", "dinput8.dll:x"] {
            assert!(blocked(&d.join(n)), "{n}");
        }
        assert!(write(&d.join("dinput8.dll."), b"x").is_err());
        assert!(!d.join("dinput8.dll").exists());
        // No file named dinput8.dll is created even in a test folder; the 8.3 case is covered by
        // resolve() (same code path as the Program Files short-name test above).
    }

    #[test]
    fn writes_are_atomic_and_stamps_unique() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("profile.yaml");
        write(&f, b"one").unwrap();
        write(&f, b"two").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        assert_eq!(std::fs::read_dir(t.path()).unwrap().count(), 1, "no temp files left");
        let a = stamp();
        let b = stamp();
        assert_ne!(a, b);
    }

    const EXE: &[u8] = b"MZ ESWC 1.80 without StarForce";
    /// Same length as EXE, other bytes.
    const SWAPPED: &[u8] = b"MZ .sforce3 SF build, same len";
    const LAUNCHER: &[u8] = b"MZ Nadeo launcher";

    /// Replaces a file by other bytes of the same length and puts its old modification time back.
    fn swap_same_size(p: &Path, b: &[u8]) {
        let old = std::fs::metadata(p).unwrap();
        assert_eq!(old.len(), b.len() as u64, "same size");
        std::fs::write(p, b).unwrap();
        std::fs::File::options().write(true).open(p).unwrap().set_modified(old.modified().unwrap()).unwrap();
        let new = std::fs::metadata(p).unwrap();
        assert_eq!((new.len(), new.modified().unwrap()), (old.len(), old.modified().unwrap()));
    }

    #[test]
    fn real_cache_window_but_starts_always_check_fresh() {
        let t = tempfile::tempdir().unwrap();
        let root = fake_eswc(t.path(), EXE);
        let _g = test_protect(&[&root], allow());
        test_real_ttl();
        let exe = root.join("TmNationsESWC.exe");
        assert!(!blocked(&exe));
        swap_same_size(&exe, SWAPPED);
        // Within the 5 s window the cached answer stands for reads ...
        assert!(!blocked(&root.join("GameData").join("a.txt")));
        // ... but a start identifies again from the files and refuses.
        assert!(start_ok(&exe).is_err());
        assert!(blocked(&exe), "the fresh check also replaced the cached answer");
    }

    #[test]
    fn start_ok_allows_only_the_matched_exes() {
        let t = tempfile::tempdir().unwrap();
        let root = fake_eswc(t.path(), EXE);
        std::fs::write(root.join("GameData").join("x.exe"), b"MZ").unwrap();
        std::fs::write(root.join("other.exe"), b"MZ").unwrap();
        let _g = test_protect(&[&root], allow());
        assert!(start_ok(&root.join("TmNationsESWC.exe")).is_ok());
        assert!(start_ok(&root.join("TmNationsESWCLauncher.exe")).is_ok());
        for n in ["tmn.exe", "other.exe", "GameData/x.exe", "TMN.EXE"] {
            assert!(start_ok(&root.join(n)).is_err(), "{n}: StarForce's driver setup or any other file never starts");
        }
        let tmn = root.join("tmn.exe").to_string_lossy().into_owned();
        assert!(start_ok_all(["wine", tmn.as_str()]).is_err(), "also as the argument of a runner");
        let exe = root.join("TmNationsESWC.exe").to_string_lossy().into_owned();
        assert_eq!(start_ok_all(["wine", exe.as_str(), "/file=x"]).unwrap().len(), 2);
        // A StarForce exe anywhere else.
        let sf = t.path().join("retail");
        std::fs::create_dir_all(&sf).unwrap();
        std::fs::write(sf.join("TmNationsESWC.exe"), test_pe(&SF_SECTIONS)).unwrap();
        assert_eq!(start_ok(&sf.join("TmNationsESWC.exe")).err().as_deref(), Some(STARFORCE_MSG));
        std::fs::write(sf.join("Patched.exe"), test_pe(&PATCHED_SECTIONS)).unwrap();
        assert!(start_ok(&sf.join("Patched.exe")).is_ok());
    }

    /// The checked exe is held without write or delete sharing until the start, and still starts.
    #[cfg(windows)]
    #[test]
    fn start_guard_holds_the_exe_and_it_still_runs() {
        let t = tempfile::tempdir().unwrap();
        let sys = std::path::PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("System32").join("whoami.exe");
        let bytes = std::fs::read(&sys).unwrap();
        let root = fake_eswc(t.path(), &bytes);
        let _p = test_protect(&[&root], vec![test_variant("whoami", &[("TmNationsESWC.exe", &bytes[..])])]);
        let exe = root.join("TmNationsESWC.exe");
        let g = start_ok(&exe).unwrap();
        assert!(std::fs::OpenOptions::new().write(true).open(&exe).is_err(), "no writer while held");
        assert!(std::fs::remove_file(&exe).is_err(), "no delete while held");
        let out = std::process::Command::new(&exe).output().unwrap();
        assert!(out.status.success());
        drop(g);
        assert!(std::fs::OpenOptions::new().write(true).open(&exe).is_ok());
    }

    #[test]
    fn identification_never_follows_links_or_reads_special_files() {
        let t = tempfile::tempdir().unwrap();
        let real = t.path().join("real.exe");
        std::fs::write(&real, EXE).unwrap();
        assert_eq!(read_ident(&real).as_deref(), Some(EXE));
        assert_eq!(read_ident(t.path()), None, "a folder");
        let link = t.path().join("link.exe");
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file(&real, &link).is_ok();
        #[cfg(unix)]
        let made = std::os::unix::fs::symlink(&real, &link).is_ok();
        if made {
            assert_eq!(read_ident(&link), None, "a link is not followed");
        }
        #[cfg(unix)]
        {
            let z = t.path().join("zero.exe");
            std::os::unix::fs::symlink("/dev/zero", &z).unwrap();
            assert_eq!(read_ident(&z), None);
            let fifo = t.path().join("fifo.exe");
            let c = std::ffi::CString::new(fifo.to_string_lossy().as_bytes()).unwrap();
            if unsafe { libc::mkfifo(c.as_ptr(), 0o600) } == 0 {
                assert_eq!(read_ident(&fifo), None, "a FIFO neither hangs nor counts");
            }
        }
    }

    /// A stand-in for the protected folder (`<tmp>\Program Files (x86)\TrackMania Nations ESWC`) with the
    /// game exe `exe`, StarForce's tmn.exe/tmn.dll and some game data. Written before the folder is protected.
    fn fake_eswc(t: &Path, exe: &[u8]) -> PathBuf {
        let root = t.join("Program Files (x86)").join("TrackMania Nations ESWC");
        std::fs::create_dir_all(root.join("GameData")).unwrap();
        for (n, b) in [("TmNationsESWC.exe", exe), ("TmNationsESWCLauncher.exe", LAUNCHER), ("tmn.exe", b"MZ StarForce setup"), ("tmn.dll", b"MZ protect.dll"), ("GameData/a.txt", b"data")] {
            std::fs::write(root.join(n), b).unwrap();
        }
        root
    }

    fn allow() -> Vec<Variant> {
        vec![test_variant("test build", &[("TmNationsESWC.exe", EXE), ("TmNationsESWCLauncher.exe", LAUNCHER)])]
    }

    #[test]
    fn builtin_allowlist_never_uses_starforce_files() {
        let a = eswc_allowlist();
        assert!(!a.is_empty());
        for v in a {
            for n in v.files.keys() {
                // tmn.exe/tmn.dll are the same in the StarForce original: they must never identify a copy.
                assert!(!["tmn.exe", "tmn.dll", "tmn.dat"].contains(&n.to_lowercase().as_str()), "{n}");
            }
            assert!(v.files.keys().any(|n| n.eq_ignore_ascii_case("TmNationsESWC.exe")), "the exe the hub starts is always checked");
        }
        // Bad entries are dropped: a dinput8.dll, a path, a short hash.
        let bad = parse_allowlist(r#"{"variants":[{"name":"a","files":{"dinput8.dll":"00"}},{"name":"b","files":{"x/TmNationsESWC.exe":"0000000000000000000000000000000000000000000000000000000000000000"}},{"name":"c","files":{"TmNationsESWC.exe":"abc"}},{"name":"d","files":{}}]}"#);
        assert!(bad.is_empty());
    }

    #[test]
    fn identification_reads_only_the_named_files() {
        let t = tempfile::tempdir().unwrap();
        let root = fake_eswc(t.path(), EXE);
        let mut read: Vec<String> = Vec::new();
        let mut rec = |p: &Path| {
            read.push(p.file_name().unwrap().to_string_lossy().into_owned());
            read_ident(p)
        };
        let two = vec![test_variant("other", &[("TmNationsESWC.exe", b"MZ other")]), allow().remove(0)];
        assert_eq!(identify_with(&root, &two, &mut rec).as_deref(), Some("test build"));
        read.sort();
        assert_eq!(read, ["TmNationsESWC.exe", "TmNationsESWCLauncher.exe"], "each named file once, nothing else");
        // A mismatch stops at the first file.
        let mut n = 0;
        let sf = fake_eswc(&t.path().join("sf"), b"MZ .sforce3");
        assert_eq!(identify_with(&sf, &allow(), &mut |p: &Path| {
            n += 1;
            read_ident(p)
        }), None);
        assert_eq!(n, 1);
        assert_eq!(ident_names(&two), ["TmNationsESWC.exe", "TmNationsESWCLauncher.exe"]);
    }

    #[test]
    fn allowlisted_copy_in_the_protected_folder_is_a_normal_folder() {
        let t = tempfile::tempdir().unwrap();
        let root = fake_eswc(t.path(), EXE);
        let _g = test_protect(&[&root], allow());
        assert!(!blocked(&root));
        assert!(!blocked(&root.join("TmNationsESWC.exe")));
        assert_eq!(read_string(&root.join("GameData").join("a.txt")).as_deref(), Some("data"));
        assert!(list(&t.path().join("Program Files (x86)")).iter().any(|e| e.name == "TrackMania Nations ESWC"));
        assert!(list(&root).len() >= 5);
        write(&root.join("d3d9.dll"), b"MZ shader").unwrap();
        // The other rules stay.
        assert!(blocked(&root.join("dinput8.dll")));
        assert!(blocked(&root.join("a.txt:stream")));
        assert!(write(&root.join("dinput8.dll"), b"x").is_err());
        // The exe changes to another build of the same size with the old time: blocked from the next check on
        // (the files are hashed, size and time are not trusted).
        swap_same_size(&root.join("TmNationsESWC.exe"), SWAPPED);
        assert!(blocked(&root.join("GameData").join("a.txt")));
        assert!(read_string(&root.join("GameData").join("a.txt")).is_none());
        std::fs::write(root.join("TmNationsESWC.exe"), EXE).unwrap();
        assert!(!blocked_fresh(&root.join("TmNationsESWC.exe")));
        // The launcher missing: no full match, blocked.
        std::fs::remove_file(root.join("TmNationsESWCLauncher.exe")).unwrap();
        assert!(blocked(&root.join("TmNationsESWC.exe")));
    }

    #[test]
    fn other_copy_in_the_protected_folder_stays_blocked() {
        let t = tempfile::tempdir().unwrap();
        let root = fake_eswc(t.path(), b"MZ .sforce3 StarForce original");
        let _g = test_protect(&[&root], allow());
        for p in [root.clone(), root.join("TmNationsESWC.exe"), root.join("tmn.exe"), root.join("GameData").join("a.txt")] {
            assert!(blocked(&p), "{}", p.display());
        }
        assert!(read_string(&root.join("GameData").join("a.txt")).is_none());
        assert!(list(&root).is_empty());
        assert!(!list(&t.path().join("Program Files (x86)")).iter().any(|e| e.name == "TrackMania Nations ESWC"));
        assert!(write(&root.join("d3d9.dll"), b"x").is_err());
        assert!(!root.join("d3d9.dll").exists());
    }

    #[cfg(windows)]
    #[test]
    fn path_tricks_into_an_unidentified_folder_stay_blocked() {
        let t = tempfile::tempdir().unwrap();
        let root = fake_eswc(t.path(), b"MZ .sforce3 StarForce original");
        let _g = test_protect(&[&root], allow());
        let rs = root.to_string_lossy().to_string();
        let parent = root.parent().unwrap().to_path_buf();
        for p in [
            format!(r"\\?\{rs}\TmNationsESWC.exe"),
            format!(r"\\.\{rs}\TmNationsESWC.exe"),
            format!(r"{rs}.\TmNationsESWC.exe"),
            format!(r"{rs} \GameData\a.txt"),
            format!(r"{}\Other\..\TrackMania Nations ESWC\a", parent.display()),
            format!(r"{}/TRACKMANIA NATIONS ESWC/GameData", parent.display()),
            format!(r"{rs}\GameData\a.txt:evil"),
        ] {
            assert!(blocked(Path::new(&p)), "{p}");
        }
        if let Some(short) = short_name(&root) {
            assert!(blocked(&short.join("TmNationsESWC.exe")), "{}", short.display());
        }
        // A junction elsewhere pointing at the folder, and one at its parent.
        let j = t.path().join("j");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&j).arg(&root).output().map(|o| o.status.success()).unwrap_or(false);
        if made {
            assert!(blocked(&j.join("TmNationsESWC.exe")));
            assert!(list(&j).is_empty());
            let _ = std::fs::remove_dir(&j);
        }
        let jp = t.path().join("jp");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&jp).arg(&parent).output().map(|o| o.status.success()).unwrap_or(false);
        if made {
            assert!(blocked(&jp.join("TrackMania Nations ESWC").join("a.txt")));
            let _ = std::fs::remove_dir(&jp);
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn wine_prefix_copy_is_identified_by_the_same_files() {
        let t = tempfile::tempdir().unwrap();
        let ok = fake_eswc(&t.path().join("ok/drive_c"), EXE);
        let sf = fake_eswc(&t.path().join("sf/drive_c"), b"MZ .sforce3");
        let _g = test_protect(&[], allow());
        assert!(!blocked(&ok.join("GameData/a.txt")));
        assert!(blocked(&ok.join("dinput8.dll")));
        assert!(blocked(&sf.join("GameData/a.txt")));
        assert!(blocked(&sf));
    }

    #[test]
    fn starforce_exe_is_found_by_its_pe_sections() {
        let sf: Vec<String> = SF_SECTIONS.iter().map(|s| s.to_string()).collect();
        assert_eq!(pe_sections(&test_pe(&SF_SECTIONS)).unwrap(), sf);
        assert!(starforce_sections(&sf));
        assert!(!starforce_sections(&PATCHED_SECTIONS.map(String::from)));
        assert!(!starforce_sections(&[".text".into(), ".brick".into()]), ".brick alone proves nothing");
        assert_eq!(pe_sections(b"MZ too short"), None);
        assert_eq!(pe_sections(b"not a PE at all"), None);
        // On disk: only the header is read; a StarForce exe makes its folder a StarForce game.
        let t = tempfile::tempdir().unwrap();
        let (a, b, c) = (t.path().join("sf"), t.path().join("patched"), t.path().join("none"));
        for d in [&a, &b, &c] {
            std::fs::create_dir_all(d).unwrap();
        }
        let mut big = test_pe(&SF_SECTIONS);
        big.extend(vec![0x41u8; 1 << 20]);
        std::fs::write(a.join("TmNationsESWC.exe"), &big).unwrap();
        std::fs::write(b.join("TmNationsESWC.exe"), test_pe(&PATCHED_SECTIONS)).unwrap();
        std::fs::write(c.join("readme.txt"), b"x").unwrap();
        assert!(starforce_exe(&a.join("TmNationsESWC.exe")) && !starforce_exe(&b.join("TmNationsESWC.exe")));
        assert!(starforce_dir(&a) && !starforce_dir(&b) && !starforce_dir(&c));
        std::fs::write(c.join("TmSunrise.exe"), test_pe(&[".text", ".sforce4"])).unwrap();
        assert!(starforce_dir(&c), "any TrackMania exe, any StarForce version");
    }

    #[test]
    fn dinput8_is_blocked_everywhere() {
        let p = Path::new("C:/Users/x/Games/TMN-ESWC-inoffiziell/DINPUT8.DLL");
        assert!(blocked(p));
        assert!(read_string(p).is_none());
        assert!(write(p, b"x").is_err());
        assert!(!blocked(Path::new("C:/Users/x/Games/TMN-ESWC-inoffiziell/dinput8.dll.v1.0.0")));
    }
}
