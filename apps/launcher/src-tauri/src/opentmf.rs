//! OpenTMF as a game of its own: the open-source rewrite of TMNF (github.com/cheatoskar/OpenTMF).
//!
//! What is installed comes from OpenTMF's own `install.json` in its data folder; its programs are never
//! run to find out. That file is written by OpenTMF at its first start and only read here, so a copy TM
//! Horizon just installed is found by its folder until then.
//!
//! TM Horizon installs and removes the copy in `%LOCALAPPDATA%\Programs\OpenTMF`. It does not update it:
//! OpenTMF updates itself and its mods, and two updaters in one folder would get in each other's way.

use crate::scan::InstallInfo;
use crate::state::AppState;
use crate::{fsx, platform};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

pub const GAME: &str = "opentmf";
pub const REPO: &str = "cheatoskar/OpenTMF";
const ZIP: &str = "opentmf-windows-x64.zip";
const SUMS: &str = "SHA256SUMS.txt";
const EXE: &str = "OpenTMF.exe";
/// Everything that keeps files of the folder open.
pub const PROCESSES: [&str; 3] = ["opentmf.exe", "tmf-client.exe", "render-bench.exe"];
/// Held by OpenTMF's own updater while it works in the folder.
const UPDATE_LOCK: &str = ".opentmf-update.lock";
const LOCK_STALE_S: u64 = 600;

/// There is a Windows download only so far.
pub const SUPPORTED: bool = cfg!(windows);

/// OpenTMF's data folder (settings, mods, install.json). Never the place of its programs.
fn data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return platform::local_app_data().map(|d| d.join("tmnf-rust"));
    #[cfg(not(windows))]
    return std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .map(|d| d.join("tmnf-rust"));
}

/// Where TM Horizon puts OpenTMF.
fn own_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    return platform::local_app_data().map(|d| d.join("Programs").join("OpenTMF"));
    #[cfg(not(windows))]
    return None;
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Found {
    pub path: String,
    pub exe: String,
    /// None until OpenTMF was started once.
    pub version: Option<String>,
}

/// The installed copy: what install.json names (when its exe is still there), else the copy in `own`.
pub fn find(data: Option<&Path>, own: Option<&Path>) -> Option<Found> {
    let named = data.and_then(|d| fsx::read_string(&d.join("install.json"))).and_then(|s| from_json(&s)).filter(|f| fsx::is_file(Path::new(&f.exe)));
    named.or_else(|| {
        let dir = own?;
        let exe = dir.join(EXE);
        fsx::is_file(&exe).then(|| Found { path: dir.to_string_lossy().into(), exe: exe.to_string_lossy().into(), version: None })
    })
}

fn from_json(s: &str) -> Option<Found> {
    let v: Value = serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()?;
    let text = |k: &str| v[k].as_str().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
    let (path, exe) = (text("path")?, text("exe")?);
    // Both absolute, and the program inside the folder it says it is installed in.
    let (p, e) = (Path::new(&path), Path::new(&exe));
    if !p.is_absolute() || !e.is_absolute() || !fsx::is_inside(e, p) {
        return None;
    }
    Some(Found { version: text("version").filter(|v| v.len() <= 40), path, exe })
}

/// OpenTMF's entry in the scan result.
pub fn installs() -> Vec<InstallInfo> {
    find(data_dir().as_deref(), own_dir().as_deref())
        .map(|f| InstallInfo { source: "OpenTMF".into(), modified: fsx::mtime_iso(Path::new(&f.exe)), note: f.version.map(|v| format!("Version {v}")), path: f.path, exe: Some(f.exe), ..Default::default() })
        .into_iter()
        .collect()
}

fn running() -> Option<String> {
    let r = platform::running_process_names();
    PROCESSES.iter().find(|n| r.iter().any(|p| p.eq_ignore_ascii_case(n))).map(|n| n.to_string())
}

/// OpenTMF's updater is working in the folder (a lock older than ten minutes is left over).
fn updating(dir: &Path) -> bool {
    std::fs::metadata(dir.join(UPDATE_LOCK)).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().map_or(true, |e| e.as_secs() < LOCK_STALE_S))
}

/// The SHA-256 `SHA256SUMS.txt` gives for a file (`<hex>  <name>`, also `*<name>`).
pub fn sum_of(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hex, file) = l.trim().split_once(char::is_whitespace)?;
        let ok = file.trim().trim_start_matches('*') == name && hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit());
        ok.then(|| hex.to_lowercase())
    })
}

/// Unpacks the checked ZIP next to `dir` and moves it there in one step: a stopped install leaves no
/// half-filled OpenTMF folder.
pub fn unpack(zip: &Path, dir: &Path) -> Result<(), String> {
    if dir.exists() {
        // An empty folder is fine, anything else is not ours to overwrite.
        std::fs::remove_dir(dir).map_err(|_| format!("{} already has files in it", dir.display()))?;
    }
    let parent = dir.parent().ok_or("No folder to install into")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let tmp = parent.join(format!(".OpenTMF-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let r = crate::hosting::deps::extract_zip(zip, "", &tmp).and_then(|_| {
        if !tmp.join(EXE).is_file() {
            return Err(format!("The download has no {EXE}"));
        }
        std::fs::rename(&tmp, dir).map_err(|e| format!("{}: {e}", dir.display()))
    });
    if r.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    r
}

// ------------------------------------------------------------------ commands

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub supported: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    /// The copy in TM Horizon's folder: only that one is removed from here.
    pub removable: bool,
}

#[tauri::command(async)]
pub fn opentmf_status() -> Status {
    let own = own_dir();
    let f = find(data_dir().as_deref(), own.as_deref());
    let removable = f.as_ref().zip(own).is_some_and(|(f, o)| fsx::norm(Path::new(&f.path)) == fsx::norm(&o));
    Status { supported: SUPPORTED, removable, version: f.as_ref().and_then(|f| f.version.clone()), path: f.map(|f| f.path) }
}

/// Downloads the latest release (only on this click), checks it twice (GitHub's digest and the release's
/// own SHA256SUMS.txt) and unpacks it. Returns the version.
#[tauri::command]
pub async fn opentmf_install(app: AppHandle) -> Result<String, String> {
    crate::bg::run(move || -> Result<String, String> {
        let st = app.state::<AppState>();
        let dir = own_dir().filter(|_| SUPPORTED).ok_or("OpenTMF has no download for this system yet")?;
        if let Some(f) = find(data_dir().as_deref(), Some(&dir)) {
            return Err(format!("Already installed in {}", f.path));
        }
        let rel = crate::net::get_json(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?;
        let zip = crate::linuxsetup::pick_asset(REPO, &rel, |n, _| n == ZIP)?;
        let sums = crate::linuxsetup::pick_asset(REPO, &rel, |n, _| n == SUMS)?;
        let text = String::from_utf8_lossy(&crate::net::get_bytes(&sums.url, 1 << 16)?).into_owned();
        if sum_of(&text, ZIP).as_deref() != Some(zip.sha256.as_str()) {
            return Err(format!("{SUMS} and GitHub do not agree on {ZIP}; not downloaded"));
        }
        let file = st.cache_dir.join(format!("{}-{ZIP}", &zip.sha256[..12]));
        let r = crate::net::download_to(&zip.url, &file, 1 << 30, |got, total| {
            let _ = app.emit("game-download", json!({ "game": GAME, "received": got, "total": total }));
        })
        .and_then(|_| crate::gameinstall::sha256_file(&file))
        .and_then(|got| if got == zip.sha256 { unpack(&file, &dir) } else { Err(format!("{ZIP}: the download is damaged, try again")) });
        let _ = std::fs::remove_file(&file);
        r?;
        Ok(zip.tag)
    })
    .await
}

/// Moves TM Horizon's copy to the recycle bin. Settings, mods and tracks are in OpenTMF's data folder and stay.
#[tauri::command]
pub async fn opentmf_remove() -> Result<(), String> {
    crate::bg::run(move || -> Result<(), String> {
        let dir = own_dir().filter(|d| fsx::is_file(&d.join(EXE))).ok_or("Not installed by TM Horizon")?;
        if let Some(p) = running() {
            return Err(format!("Close OpenTMF first ({p} is running)."));
        }
        if updating(&dir) {
            return Err("OpenTMF is updating itself. Try again in a moment.".into());
        }
        crate::media::move_to_trash(&dir)?;
        Ok(())
    })
    .await
}

// ------------------------------------------------------------------ game modes

/// What a version of OpenTMF brings along, next to its exe. No file: that version has no modes to switch.
const MODES: &str = "addons.json";
const MODES_MAX: u64 = 256 * 1024;
const PICTURE_MAX: u64 = 1024 * 1024;

/// A game mode built into OpenTMF, off until it is switched on (names and texts per language, "en" always there).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mode {
    pub id: String,
    pub name: BTreeMap<String, String>,
    #[serde(default)]
    pub text: BTreeMap<String, String>,
    /// In the file: a path next to it. To the page: the picture itself (data URL), or null.
    #[serde(default)]
    pub picture: Option<String>,
    #[serde(default)]
    pub on: bool,
}

/// The modes of the copy in `dir`, in the file's order. Unknown fields and broken entries are left out.
fn modes_of(dir: &Path) -> Vec<Mode> {
    let file = dir.join(MODES);
    let small = |p: &Path, max: u64| std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= max);
    if !small(&file, MODES_MAX) {
        return vec![];
    }
    let v: Value = fsx::read_string(&file).and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()).unwrap_or_default();
    if v["schema"] != 1 {
        return vec![];
    }
    let picture = |rel: &str| {
        let p = dir.join(rel);
        if !fsx::is_inside(&p, dir) || !small(&p, PICTURE_MAX) {
            return None;
        }
        let b = std::fs::read(&p).ok().filter(|b| b.starts_with(&[0xff, 0xd8, 0xff]))?;
        use base64::Engine;
        Some(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
    };
    let list = v["addons"].as_array().cloned().unwrap_or_default();
    list.into_iter()
        .filter_map(|a| serde_json::from_value::<Mode>(a).ok())
        .filter(|m| valid_id(&m.id) && m.name.contains_key("en"))
        .take(50)
        .map(|m| Mode { picture: m.picture.as_deref().and_then(picture), on: false, ..m })
        .collect()
}

fn valid_id(id: &str) -> bool {
    (1..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// The ids switched on in a settings.toml (`[addons]`, `added = ["kart"]`).
fn added(toml: &str) -> Vec<String> {
    let Ok(d) = toml.parse::<toml_edit::DocumentMut>() else { return vec![] };
    let l = d.get("addons").and_then(|a| a.get("added")).and_then(|a| a.as_array());
    l.map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// settings.toml with one mode switched. Everything else stays, ids of other versions too.
fn with_mode(toml: &str, id: &str, on: bool) -> Result<String, String> {
    let mut d = toml.parse::<toml_edit::DocumentMut>().map_err(|e| format!("settings.toml: {e}"))?;
    let t = d.entry("addons").or_insert(toml_edit::table()).as_table_like_mut().ok_or("settings.toml: [addons] is not a table")?;
    let l = t.entry("added").or_insert(toml_edit::value(toml_edit::Array::new())).as_array_mut().ok_or("settings.toml: added is not a list")?;
    l.retain(|v| v.as_str() != Some(id));
    if on {
        l.push(id);
    }
    Ok(d.to_string())
}

fn settings_file() -> Option<PathBuf> {
    data_dir().map(|d| d.join("settings.toml"))
}

#[tauri::command(async)]
pub fn opentmf_modes() -> Vec<Mode> {
    let Some(f) = find(data_dir().as_deref(), own_dir().as_deref()) else { return vec![] };
    let Some(dir) = Path::new(&f.exe).parent() else { return vec![] };
    let on = settings_file().and_then(|p| fsx::read_string(&p)).map(|s| added(&s)).unwrap_or_default();
    modes_of(dir).into_iter().map(|m| Mode { on: on.contains(&m.id), ..m }).collect()
}

/// Switches a mode. OpenTMF writes the whole file while it runs, so only while it is closed.
#[tauri::command(async)]
pub fn opentmf_set_mode(id: String, on: bool) -> Result<(), String> {
    if !opentmf_modes().iter().any(|m| m.id == id) {
        return Err("This OpenTMF does not have that mode".into());
    }
    if running().is_some() {
        return Err("Close OpenTMF first, then switch the mode.".into());
    }
    let file = settings_file().ok_or("No data folder")?;
    let s = fsx::read_string(&file).ok_or("Start OpenTMF once first.")?;
    fsx::write(&file, with_mode(&s, &id, on)?.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_with(path: &Path, names: &[&str]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for n in names {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"x").unwrap();
        }
        z.finish().unwrap();
    }

    fn write_info(data: &Path, dir: &Path, exe: &Path) {
        std::fs::create_dir_all(data).unwrap();
        let v = json!({ "format": 1, "version": "0.4.0", "path": dir.to_string_lossy(), "exe": exe.to_string_lossy(), "updates": "self" });
        std::fs::write(data.join("install.json"), v.to_string()).unwrap();
    }

    #[test]
    fn found_by_install_json_then_by_folder() {
        let t = tempfile::tempdir().unwrap();
        let (data, own, other) = (t.path().join("tmnf-rust"), t.path().join("Programs").join("OpenTMF"), t.path().join("Desktop"));
        assert_eq!(find(Some(&data), Some(&own)), None);
        // Just installed, never started: no install.json yet.
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join(EXE), b"MZ").unwrap();
        assert_eq!(find(Some(&data), Some(&own)).unwrap().version, None);
        // The copy install.json names wins, wherever it is.
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join(EXE), b"MZ").unwrap();
        write_info(&data, &other, &other.join(EXE));
        let f = find(Some(&data), Some(&own)).unwrap();
        assert_eq!((f.path.as_str(), f.version.as_deref()), (other.to_string_lossy().as_ref(), Some("0.4.0")));
        // That copy was deleted by hand: back to the folder.
        std::fs::remove_file(other.join(EXE)).unwrap();
        assert_eq!(find(Some(&data), Some(&own)).unwrap().path, own.to_string_lossy());
    }

    #[test]
    fn install_json_must_name_a_program_in_its_own_folder() {
        let t = tempfile::tempdir().unwrap();
        let (data, dir) = (t.path().join("data"), t.path().join("OpenTMF"));
        std::fs::create_dir_all(&dir).unwrap();
        let outside = t.path().join("other.exe");
        std::fs::write(&outside, b"MZ").unwrap();
        write_info(&data, &dir, &outside);
        assert_eq!(find(Some(&data), None), None);
        std::fs::write(data.join("install.json"), "not json").unwrap();
        assert_eq!(find(Some(&data), None), None);
        std::fs::write(data.join("install.json"), r#"{"path":"OpenTMF","exe":"OpenTMF/OpenTMF.exe"}"#).unwrap();
        assert_eq!(find(Some(&data), None), None, "relative paths are not taken");
    }

    #[test]
    fn unpack_is_all_or_nothing() {
        let t = tempfile::tempdir().unwrap();
        let (good, bad, dir) = (t.path().join("good.zip"), t.path().join("bad.zip"), t.path().join("Programs").join("OpenTMF"));
        zip_with(&good, &["OpenTMF.exe", "tmf-client.exe", "fonts/a.ttf"]);
        zip_with(&bad, &["readme.md"]);
        assert!(unpack(&bad, &dir).unwrap_err().contains("OpenTMF.exe"));
        assert!(!dir.exists());
        unpack(&good, &dir).unwrap();
        assert!(dir.join("fonts").join("a.ttf").is_file());
        assert_eq!(std::fs::read_dir(dir.parent().unwrap()).unwrap().count(), 1, "nothing left next to it");
        // A folder with files in it is never overwritten.
        assert!(unpack(&good, &dir).unwrap_err().contains("already has files"));
    }

    #[test]
    fn modes_come_from_the_file_next_to_the_exe() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("OpenTMF");
        std::fs::create_dir_all(dir.join("addons")).unwrap();
        assert!(modes_of(&dir).is_empty(), "0.4.x has no list");
        std::fs::write(dir.join("addons").join("kart.jpg"), [0xff, 0xd8, 0xff, 0xe0]).unwrap();
        std::fs::write(t.path().join("outside.jpg"), [0xff, 0xd8, 0xff, 0xe0]).unwrap();
        let v = json!({ "schema": 1, "later": true, "addons": [
            { "id": "kart", "name": { "en": "Kart Items", "de": "Kart-Items" }, "text": { "en": "Boxes" }, "modes": ["items"], "picture": "addons/kart.jpg" },
            { "id": "portal", "name": { "en": "Portals" }, "picture": "addons/portal.jpg" },
            { "id": "out", "name": { "en": "Out" }, "picture": "../outside.jpg" },
            { "id": "Bad Id", "name": { "en": "x" } },
            { "id": "noname" },
        ] });
        std::fs::write(dir.join(MODES), v.to_string()).unwrap();
        let l = modes_of(&dir);
        assert_eq!(l.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["kart", "portal", "out"], "the file's order");
        assert!(l[0].picture.as_deref().unwrap().starts_with("data:image/jpeg;base64,"));
        assert_eq!(l[0].name["de"], "Kart-Items");
        assert_eq!((&l[1].picture, &l[2].picture), (&None, &None), "missing, and not from outside the folder");
        std::fs::write(dir.join(MODES), r#"{"schema":2,"addons":[]}"#).unwrap();
        assert!(modes_of(&dir).is_empty());
    }

    /// `OPENTMF_DIR=<unpacked package> cargo test real_package -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn modes_of_a_real_package() {
        let dir = PathBuf::from(std::env::var("OPENTMF_DIR").expect("OPENTMF_DIR"));
        let raw: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(MODES)).unwrap()).unwrap();
        let l = modes_of(&dir);
        for m in &l {
            println!("{} {:?} picture {}", m.id, m.name, m.picture.as_ref().map_or(0, String::len));
            assert!(m.picture.is_some() && m.text.contains_key("en"), "{}", m.id);
            let on = with_mode("[graphics]\nmsaa = 8\n", &m.id, true).unwrap();
            assert_eq!(added(&on), [m.id.as_str()]);
        }
        assert_eq!(l.len(), raw["addons"].as_array().unwrap().len(), "no entry left out");
    }

    #[test]
    fn switching_a_mode_keeps_the_rest_of_the_settings() {
        let s = "# mine\n[graphics]\nresolution = [2560, 1440] # wide\nmsaa = 8\n";
        let on = with_mode(s, "kart", true).unwrap();
        assert!(on.starts_with(s), "{on}");
        assert_eq!(added(&on), ["kart"]);
        assert_eq!(added(&with_mode(&on, "kart", true).unwrap()), ["kart"], "once");
        assert_eq!(added(&with_mode(&on, "kart", false).unwrap()), Vec::<String>::new());
        let other = "[addons]\nadded = [\"future\", \"kart\"]\nnote = 1\n[audio]\nvolume = 3\n";
        let off = with_mode(other, "kart", false).unwrap();
        assert_eq!(added(&off), ["future"], "ids of other versions stay");
        assert!(off.contains("note = 1") && off.contains("[audio]\nvolume = 3"));
        assert!(with_mode("not = [toml", "kart", true).is_err(), "a damaged file is not overwritten");
        assert!(with_mode("addons = 3", "kart", true).is_err());
    }

    #[test]
    fn sums_and_update_lock() {
        let h = "AB".repeat(32);
        let s = format!("{}  opentmf.apk\r\n{h} *{ZIP}\r\n", "0".repeat(64));
        assert_eq!(sum_of(&s, ZIP), Some("ab".repeat(32)));
        assert_eq!(sum_of(&format!("1234  {ZIP}"), ZIP), None);
        assert_eq!(sum_of("", ZIP), None);
        let t = tempfile::tempdir().unwrap();
        assert!(!updating(t.path()));
        std::fs::write(t.path().join(UPDATE_LOCK), b"").unwrap();
        assert!(updating(t.path()));
    }
}
