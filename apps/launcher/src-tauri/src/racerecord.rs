//! "Race the record" (TMNF and TMUF): downloads the TMX record replay of a map, saves it under the game's
//! `Tracks\Replays\Downloaded\` and opens it like a double-clicked file (`commands::open_map_in`: a running
//! game gets it handed over, otherwise the game starts with it). The game then shows its own
//! "Play against / Watch" dialog. Nothing is written into the game's memory and no ghost is drawn here.
//!
//! The record lookup is the one the client bridge answers `/v1/tmx/record` with, over the same one-request-
//! per-second TMX gate (`clientbridge::shared_tmx`).

use crate::clientbridge::Tmx;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Largest replay taken from TMX (the bridge allows the same for maps).
const MAX_REPLAY: u64 = 8 << 20;
/// A record answer (also "no record") is kept this long.
const INFO_TTL: Duration = Duration::from_secs(600);

/// The games this works for: the Forever pair.
pub fn supported(game: &str) -> bool {
    matches!(game, "tmnf" | "tmuf")
}

/// The TMX sites to ask, the game's own first (a Stadium map can be on either Forever site).
pub fn sites(game: &str) -> &'static [&'static str] {
    match game {
        "tmnf" => &["tmnf.exchange", "tmuf.exchange"],
        "tmuf" => &["tmuf.exchange", "tmnf.exchange"],
        _ => &[],
    }
}

/// A map UID as TMX and the game write it.
pub fn valid_uid(uid: &str) -> bool {
    !uid.is_empty() && uid.len() <= 40 && uid.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordInfo {
    pub site: String,
    pub replay_id: i64,
    /// The record time in ms (-1 unknown).
    pub time: i64,
    pub player: String,
}

/// The record replay of a map (by UID), or None when TMX has no record for it. Err: TMX did not answer.
pub fn lookup(tmx: &dyn Tmx, game: &str, uid: &str) -> Result<Option<RecordInfo>, String> {
    if !supported(game) || !valid_uid(uid) {
        return Err("Not available for this game".into());
    }
    let mut answered = false;
    for host in sites(game) {
        let url = format!("https://{host}/api/tracks?uid={uid}&fields=TrackId,TrackName,WRReplay.ReplayId,WRReplay.ReplayTime,WRReplay.User.Name");
        let Ok(v) = tmx.get_json(&url) else { continue };
        answered = true;
        if let Some(info) = record_from(&v, host) {
            return Ok(Some(info));
        }
    }
    if answered { Ok(None) } else { Err("TMX did not answer".into()) }
}

/// The record out of a TMX `tracks` answer (None: no track or no record replay).
fn record_from(v: &Value, host: &str) -> Option<RecordInfo> {
    let t = v.get("Results")?.as_array()?.first()?;
    let rid = t.pointer("/WRReplay/ReplayId")?.as_i64()?;
    Some(RecordInfo {
        site: host.to_string(),
        replay_id: rid,
        time: t.pointer("/WRReplay/ReplayTime").and_then(|x| x.as_i64()).unwrap_or(-1),
        player: t.pointer("/WRReplay/User/Name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
    })
}

/// The replay file of a record (a GBX file, nothing else is accepted).
pub fn fetch_replay(tmx: &dyn Tmx, info: &RecordInfo) -> Result<Vec<u8>, String> {
    let b = tmx.get_bytes(&format!("https://{}/recordgbx/{}", info.site, info.replay_id), MAX_REPLAY)?;
    if b.starts_with(b"GBX") { Ok(b) } else { Err("TMX did not send a replay".into()) }
}

/// File name of a saved record: `<map> - <player>.Replay.Gbx`, both parts cut to 40 characters of
/// `[A-Za-z0-9 _.-]` (anything else becomes `_`), never empty.
pub fn replay_file_name(map: &str, player: &str) -> String {
    fn part(s: &str) -> String {
        let cut: String = s
            .chars()
            .take(40)
            .map(|c| if c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.') { c } else { '_' })
            .collect();
        cut.trim_matches(|c| c == ' ' || c == '.').to_string()
    }
    let (m, p) = (part(map), part(player));
    format!("{} - {}.Replay.Gbx", if m.is_empty() { "TMX record" } else { &m }, if p.is_empty() { "record" } else { &p })
}

/// Where a Forever record replay is saved: the game's `Tracks\Replays\Downloaded` (the same folder the
/// .Gbx dialog and TMX downloads use, `gbxopen::target_dir`) and the user folder around it.
pub fn target_dir(game: &str, docs: &Path, install_dir: &Path) -> Option<(PathBuf, PathBuf)> {
    if !supported(game) {
        return None;
    }
    let (dir, user) = crate::gbxopen::target_dir(game, true, docs, install_dir, None)?;
    Some((dir, user?))
}

fn cache() -> &'static Mutex<HashMap<String, (Instant, Option<RecordInfo>)>> {
    static C: std::sync::OnceLock<Mutex<HashMap<String, (Instant, Option<RecordInfo>)>>> = std::sync::OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// `lookup` with the answers kept for 10 minutes (the map list asks for every visible map).
fn lookup_cached(tmx: &dyn Tmx, game: &str, uid: &str) -> Result<Option<RecordInfo>, String> {
    let key = format!("{game}|{uid}");
    if let Some((at, v)) = cache().lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        if at.elapsed() < INFO_TTL {
            return Ok(v.clone());
        }
    }
    let v = lookup(tmx, game, uid)?;
    cache().lock().unwrap_or_else(|e| e.into_inner()).insert(key, (Instant::now(), v.clone()));
    Ok(v)
}

/// UID and name of a saved map file.
fn map_identity(path: &Path) -> Result<(String, String), String> {
    if crate::fsx::blocked(path) {
        return Err("Not a map file".into());
    }
    let bytes = crate::fsx::read_bytes_prefix(path, 1 << 20).ok_or("File not found")?;
    let info = crate::gbx::parse(&bytes)?;
    let uid = info.uid.filter(|u| valid_uid(u)).ok_or("The map has no UID")?;
    Ok((uid, info.name.unwrap_or_default()))
}

/// Strips the Nadeo formatting codes (`$o`, `$fff`) from a map name.
fn plain_name(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        match it.peek().copied() {
            Some('$') => {
                out.push('$');
                it.next();
            }
            Some(h) if h.is_ascii_hexdigit() => {
                for _ in 0..3 {
                    if it.peek().is_some_and(|x| x.is_ascii_hexdigit()) {
                        it.next();
                    }
                }
            }
            Some(_) => {
                it.next();
            }
            None => {}
        }
    }
    out
}

fn check_map(st: &crate::state::AppState, game_id: &str, path: &str) -> Result<(PathBuf, crate::scan::InstallInfo), String> {
    if !supported(game_id) {
        return Err("Only TrackMania Nations Forever and United Forever".into());
    }
    let install = st.install(game_id).ok_or("Not installed")?;
    let p = PathBuf::from(path);
    if !p.to_string_lossy().to_lowercase().ends_with(".challenge.gbx") {
        return Err("Not a map file".into());
    }
    crate::commands::map_path_ok_in(&p, crate::platform::documents_dir().as_deref(), Path::new(&install.path), &[])?;
    Ok((p, install))
}

#[tauri::command]
pub async fn race_record_info(app: tauri::AppHandle, game_id: String, path: String) -> Option<RecordInfo> {
    crate::bg::run(move || {
        let st = tauri::Manager::state::<crate::state::AppState>(&app);
        let (p, _) = check_map(&st, &game_id, &path).ok()?;
        let (uid, _) = map_identity(&p).ok()?;
        lookup_cached(crate::clientbridge::shared_tmx(), &game_id, &uid).ok().flatten()
    })
    .await
}

#[tauri::command]
pub async fn race_record(app: tauri::AppHandle, game_id: String, profile: Option<String>, path: String) -> crate::commands::ActionResult {
    use crate::commands::fail;
    crate::bg::run(move || {
        let st = tauri::Manager::state::<crate::state::AppState>(&app);
        let (p, install) = match check_map(&st, &game_id, &path) {
            Ok(x) => x,
            Err(e) => return fail(e),
        };
        let (uid, name) = match map_identity(&p) {
            Ok(x) => x,
            Err(e) => return fail(e),
        };
        let tmx = crate::clientbridge::shared_tmx();
        let info = match lookup_cached(tmx, &game_id, &uid) {
            Ok(Some(i)) => i,
            Ok(None) => return fail("TMX has no record replay for this map"),
            Err(e) => return fail(e),
        };
        let Some(docs) = crate::platform::documents_dir() else { return fail("The Documents folder was not found") };
        let Some((dir, user)) = target_dir(&game_id, &docs, Path::new(&install.path)) else { return fail("No folder for the replay") };
        let bytes = match fetch_replay(tmx, &info) {
            Ok(b) => b,
            Err(e) => return fail(e),
        };
        let file = dir.join(replay_file_name(&plain_name(&name), &info.player));
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&file, &bytes)) {
            return fail(format!("Could not save the replay: {e}"));
        }
        // The same way maps are opened on Forever: handed to the running game, or the game starts with the file.
        crate::commands::open_map_in(&app, &st, game_id, profile, file.to_string_lossy().into_owned(), install, &[user])
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Fake(Value, Vec<u8>);
    impl Tmx for Fake {
        fn get_json(&self, _: &str) -> Result<Value, String> {
            Ok(self.0.clone())
        }
        fn get_bytes(&self, _: &str, _: u64) -> Result<Vec<u8>, String> {
            Ok(self.1.clone())
        }
    }

    #[test]
    fn only_the_forever_pair() {
        assert!(supported("tmnf") && supported("tmuf"));
        assert!(!supported("tmn-eswc") && !supported("tm2020") && !supported(""));
    }

    #[test]
    fn file_names_are_safe_and_never_empty() {
        assert_eq!(replay_file_name("A01 - Race", "Wirtual"), "A01 - Race - Wirtual.Replay.Gbx");
        assert_eq!(replay_file_name("a/b\\c:d*e?", "x|y"), "a_b_c_d_e_ - x_y.Replay.Gbx");
        assert_eq!(replay_file_name("", "  .."), "TMX record - record.Replay.Gbx");
        assert_eq!(replay_file_name(&"a".repeat(100), "d").len(), 40 + 3 + 1 + ".Replay.Gbx".len());
        assert!(!replay_file_name("..\\..\\x", "y").contains(['\\', '/']));
    }

    #[test]
    fn name_codes_are_removed() {
        assert_eq!(plain_name("$o$f00A01$z - $$Race"), "A01 - $Race");
    }

    #[test]
    fn replay_goes_to_the_downloaded_folder_of_the_user_dir() {
        let docs = Path::new("C:\\Users\\me\\Documents");
        let (dir, user) = target_dir("tmnf", docs, Path::new("C:\\Games\\TmNationsForever")).unwrap();
        assert!(dir.ends_with(Path::new("Tracks").join("Replays").join("Downloaded")));
        assert!(dir.starts_with(&user) && user.starts_with(docs));
        assert!(target_dir("tm2020", docs, Path::new("C:\\Games\\x")).is_none());
        assert!(target_dir("tmn-eswc", docs, Path::new("C:\\Games\\x")).is_none());
    }

    #[test]
    fn record_lookup_and_download() {
        let answer = json!({ "Results": [ { "TrackId": 7, "WRReplay": { "ReplayId": 99, "ReplayTime": 23140, "User": { "Name": "Wirtual" } } } ] });
        let f = Fake(answer, b"GBX\x06\x00".to_vec());
        let r = lookup(&f, "tmnf", "abcDEF123").unwrap().unwrap();
        assert_eq!((r.replay_id, r.time, r.player.as_str(), r.site.as_str()), (99, 23140, "Wirtual", "tmnf.exchange"));
        assert_eq!(fetch_replay(&f, &r).unwrap(), b"GBX\x06\x00");
        // a map without a record, and a bad answer file
        assert_eq!(lookup(&Fake(json!({ "Results": [ { "TrackId": 7 } ] }), vec![]), "tmuf", "abc").unwrap(), None);
        assert_eq!(lookup(&Fake(json!({ "Results": [] }), vec![]), "tmuf", "abc").unwrap(), None);
        assert!(fetch_replay(&Fake(json!({}), b"<html>".to_vec()), &r).is_err());
        assert!(lookup(&f, "tm2020", "abc").is_err());
        assert!(lookup(&f, "tmnf", "bad uid").is_err());
    }
}
