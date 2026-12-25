//! "4 GB of memory" for Nations ESWC, Sunrise and Original. These 2006 exes are 32-bit without the large
//! address flag, so Windows gives them 2 GB of address space. With big textures, a high resolution and a
//! graphics wrapper that can run out, and the game then loses textures (black areas) or closes.
//!
//! - One bit in the exe's file header (`IMAGE_FILE_LARGE_ADDRESS_AWARE`); code and addresses stay the same.
//! - Only the three exes below, found by SHA-256 before, and checked by SHA-256 after. Off clears the bit
//!   again, which gives back the identical file, so there is no backup and no journal: the file says it all.
//! - Refused: game running, any other exe, StarForce, the protected ESWC folder (known by its exe's hash),
//!   an installed Horizon Client that does not know these exes yet (it would stay off).
//! - TMNF and TMUF are left out: TMLoader starts exes of its own, and the Competition Patch expects known ones.
//! - A folder only an administrator may write: one UAC prompt copies the checked file (`elevate.rs`).
//!
//! Experimental: not tested in the game. Errors are short codes, the UI has the texts.

use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::horizonhost::sha256_hex;

struct Known {
    game: &'static str,
    exe: &'static str,
    off: &'static str,
    on: &'static str,
}

const KNOWN: [Known; 3] = [
    Known { game: "tmn-eswc", exe: "TmNationsESWC.exe", off: "983bd12724739dcb0f876aeb3a4259154b068940f5167f57ede750ca452d8068", on: "f73bb0444bca8f72517a4be5a9e0fcf235266c3306ad05e58f223c93e60068b4" },
    Known { game: "tm-sunrise", exe: "TmSunrise.exe", off: "e59dfc7eaa5314e85b2b0df6f40ef7ba01a23bd5a9525f84407f5dff301df4fe", on: "9318380da7120c9eea55bb05ddae3c7125b1e554edade75c903f304d791484f5" },
    Known { game: "tm-original", exe: "TMORIGINAL.EXE", off: "75e129d769f4595ddde54a8ef484162915bc2bf998c1a2139cc963294fe8175e", on: "cf494e57bf5c3db43075e0edb4322c12c86e78a0a5c1e2d5cb1213d5ec3ac068" },
];

/// The first Horizon Client that accepts an exe with the flag.
const FIRST_CLIENT: &str = "0.4.6";
const FLAG: u8 = 0x20;

/// The hash of the untouched exe for an exe with the flag; any other hash as it is.
pub fn untouched(sha: &str) -> &str {
    KNOWN.iter().find(|k| k.on == sha).map_or(sha, |k| k.off)
}

/// The exe with the flag set or cleared. None: not a PE file.
fn with_flag(exe: &[u8], on: bool) -> Option<Vec<u8>> {
    let pe = u32::from_le_bytes(exe.get(0x3c..0x40)?.try_into().ok()?) as usize;
    if exe.get(pe..pe.checked_add(4)?)? != b"PE\0\0" {
        return None;
    }
    let mut b = exe.to_vec();
    let at = b.get_mut(pe + 0x16)?;
    *at = if on { *at | FLAG } else { *at & !FLAG };
    Some(b)
}

/// On, off, or an error code for an exe that is not one of the three.
fn state_of(exe: &[u8], k: &Known) -> Result<bool, String> {
    match sha256_hex(exe) {
        s if s == k.on => Ok(true),
        s if s == k.off => Ok(false),
        _ => Err("otherExe".into()),
    }
}

fn known(game: &str) -> Result<&'static Known, String> {
    KNOWN.iter().find(|k| k.game == game).ok_or_else(|| "unsupported".into())
}

fn read(exe: &Path) -> Result<Vec<u8>, String> {
    let dir = exe.parent().ok_or("notInstalled")?;
    if crate::fsx::blocked(exe) || crate::fsx::norm(dir) == crate::fsx::norm(&crate::fsx::eswc_protected_dir()) || crate::fsx::starforce_dir(dir) {
        return Err("blocked".into());
    }
    std::fs::read(&*crate::platform::ci(exe)).map_err(|_| "notInstalled".to_string())
}

/// Switches the flag in `exe`. `elevated` (one UAC prompt) is used when only an administrator may write there.
fn set_in(exe: &Path, k: &Known, on: bool, data: &Path, elevated: Option<crate::dxvk::Elevated>) -> Result<(), String> {
    let old = read(exe)?;
    if state_of(&old, k)? == on {
        return Ok(());
    }
    let new = with_flag(&old, on).ok_or("otherExe")?;
    if state_of(&new, k)? != on {
        return Err("otherExe".into());
    }
    let dir = exe.parent().ok_or("notInstalled")?;
    if crate::elevate::writable(dir).map_err(|e| format!("write:{e}"))? {
        crate::fsx::write(exe, &new).map_err(|e| format!("write:{e}"))?;
    } else {
        let run = elevated.ok_or("needAdmin")?;
        let stage = data.join("memory4g").join(crate::fsx::stamp());
        let file = stage.join(k.exe);
        let r = crate::fsx::write(&file, &new).map_err(|e| format!("write:{e}")).and_then(|_| run(&[crate::elevate::Op::Copy { from: file.clone(), to: exe.to_path_buf() }]));
        let _ = std::fs::remove_dir_all(&stage);
        r?;
    }
    match read(exe).and_then(|b| state_of(&b, k)) {
        Ok(s) if s == on => Ok(()),
        _ => Err("verify".into()),
    }
}

/// The installed client is too old for an exe with the flag.
fn client_too_old(installed: Option<&str>) -> bool {
    installed.is_some_and(|v| crate::updates::is_newer(FIRST_CLIENT, v))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemState {
    pub supported: bool,
    pub reason: Option<String>,
    pub on: bool,
    pub admin: bool,
}

fn exe_of(st: &crate::state::AppState, k: &Known) -> Result<PathBuf, String> {
    let exe = PathBuf::from(st.install(k.game).and_then(|i| i.exe).ok_or("notInstalled")?);
    // The game's own exe, not a launcher beside it.
    if exe.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(k.exe)) {
        Ok(exe)
    } else {
        Err("otherExe".into())
    }
}

#[tauri::command]
pub async fn memory4g_state(app: tauri::AppHandle, game_id: String) -> MemState {
    crate::bg::run(move || {
        let st = tauri::Manager::state::<crate::state::AppState>(&app);
        let look = || -> Result<(bool, bool), String> {
            let k = known(&game_id)?;
            let exe = exe_of(&st, k)?;
            let on = state_of(&read(&exe)?, k)?;
            let admin = exe.parent().is_some_and(|d| crate::elevate::writable(d) == Ok(false));
            Ok((on, admin))
        };
        match look() {
            Ok((on, admin)) => MemState { supported: true, reason: None, on, admin },
            Err(e) => MemState { supported: false, reason: Some(e), on: false, admin: false },
        }
    })
    .await
}

#[tauri::command]
pub async fn memory4g_set(app: tauri::AppHandle, game_id: String, on: bool) -> Result<(), String> {
    crate::bg::run(move || -> Result<(), String> {
        let st = tauri::Manager::state::<crate::state::AppState>(&app);
        let k = known(&game_id)?;
        let exe = exe_of(&st, k)?;
        if crate::optimize::game_running(&st, &game_id) {
            return Err("running".into());
        }
        if on && client_too_old(exe.parent().and_then(crate::horizonhost::installed_client).as_deref()) {
            return Err("client".into());
        }
        set_in(&exe, k, on, &st.data_dir, Some(&crate::elevate::run))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pe(characteristics: u16) -> Vec<u8> {
        let mut b = vec![0u8; 0x200];
        b[0x3c] = 0x40;
        b[0x40..0x44].copy_from_slice(b"PE\0\0");
        b[0x56..0x58].copy_from_slice(&characteristics.to_le_bytes());
        b
    }

    #[test]
    fn only_the_one_bit_changes_and_off_gives_the_same_file() {
        let old = pe(0x030f);
        let new = with_flag(&old, true).unwrap();
        assert_eq!((new[0x56], new[0x57]), (0x2f, 0x03));
        assert_eq!(old.iter().zip(&new).filter(|(a, b)| a != b).count(), 1);
        assert_eq!(with_flag(&new, false).unwrap(), old);
        assert_eq!(with_flag(&old, false).unwrap(), old);
        for bad in [&b"MZ"[..], &[0u8; 0x200][..], &[0xffu8; 0x200][..]] {
            assert!(with_flag(bad, true).is_none());
        }
    }

    #[test]
    fn switches_on_and_off_and_leaves_other_exes_alone() {
        let t = tempfile::tempdir().unwrap();
        let exe = t.path().join("Game").join("TMORIGINAL.EXE");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        let (off, on) = (pe(0x030f), pe(0x032f));
        let (h_off, h_on): (&'static str, &'static str) = (sha256_hex(&off).leak(), sha256_hex(&on).leak());
        let k = Known { game: "tm-original", exe: "TMORIGINAL.EXE", off: h_off, on: h_on };
        std::fs::write(&exe, &off).unwrap();
        set_in(&exe, &k, true, t.path(), None).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), on);
        set_in(&exe, &k, true, t.path(), None).unwrap();
        set_in(&exe, &k, false, t.path(), None).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), off);
        let other = pe(0x0102);
        std::fs::write(&exe, &other).unwrap();
        assert_eq!(set_in(&exe, &k, true, t.path(), None), Err("otherExe".into()));
        assert_eq!(std::fs::read(&exe).unwrap(), other);
        assert_eq!(std::fs::read_dir(exe.parent().unwrap()).unwrap().count(), 1, "no files left behind");
    }

    #[test]
    fn hashes_and_client_version() {
        assert_eq!(untouched(KNOWN[2].on), KNOWN[2].off);
        assert_eq!(untouched("abc"), "abc");
        for k in &KNOWN {
            assert!(crate::horizonhost::KNOWN_EXES.iter().any(|(g, h, _)| *g == k.game && *h == k.off));
        }
        assert!(client_too_old(Some("0.3.3")) && client_too_old(Some("0.4.5")));
        assert!(!client_too_old(Some("0.4.6")) && !client_too_old(Some("0.5.0")) && !client_too_old(None));
        assert!(known("tmnf").is_err());
    }

    /// The real exes of this PC (read only): `TM_RE=C:\...\tm-re cargo test real_exes -- --ignored`.
    #[test]
    #[ignore]
    fn real_exes() {
        let root = PathBuf::from(std::env::var("TM_RE").unwrap());
        for (k, rel) in KNOWN.iter().zip(["eswc/TmNationsESWC.exe", "tms/TmSunrise.exe", "tmo/TMORIGINAL.EXE"]) {
            let b = std::fs::read(root.join(rel)).unwrap();
            assert_eq!(state_of(&b, k), Ok(false));
            assert_eq!(state_of(&with_flag(&b, true).unwrap(), k), Ok(true));
        }
    }
}
