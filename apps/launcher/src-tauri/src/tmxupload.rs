//! TMX replay auto-upload (off by default, per game).
//!
//! TMX has no upload API with tokens: `POST /api/replays/upload` takes the site's own session
//! cookie plus an antiforgery token from `<exchange>/replayupload`. So the upload runs where the
//! player is already signed in: a hidden webview on the embedded browser's WebView2 profile
//! (`EmbeddedWeb`, see web.rs), on the exchange's own origin. Rust hands it the replay bytes and
//! gets back only status codes and the track id; cookies and tokens never leave WebView2.
//!
//! Sources:
//! - the 100% TMX game mod's bridge on 127.0.0.1:27311-27315 (pairing with Allow in the game,
//!   `/v1/next`, `/v1/file`, `/v1/result`), the same protocol as the browser extension;
//! - new replay files of ESWC / Sunrise / Original: the game's replay folder (written by the
//!   Horizon Host's ESWC Autosave plugin or the old ESWC Autosave) and the host's REPLAY_SAVED log
//!   lines (`<game>\horizon\logs\*.log`);
//! - "Upload replay..." by hand.
//!
//! While auto-upload is on, a tiny local endpoint (`GET /v1/uploader` on 127.0.0.1:27321-27325)
//! tells the browser extension that TM Horizon takes the mod's replays, so it stops pulling them
//! and nothing is uploaded twice. Design notes: docs/design/tmx-autoupload.md.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The 100% TMX mod's ports, probed in this order (same list as its bridge.cpp and bridge.js).
pub const MOD_PORTS: [u16; 5] = [27311, 27312, 27313, 27314, 27315];
/// TM Horizon's handover endpoint for the browser extension.
pub const HANDOVER_PORTS: [u16; 5] = [27321, 27322, 27323, 27324, 27325];
/// Games with auto-upload.
pub const GAMES: [&str; 5] = ["tmnf", "tmuf", "tmn-eswc", "tm-original", "tm-sunrise"];
/// Version of the game switch (`gameSwitch` in the handover answer, `POST /v1/upload/switch` on the client bridge).
pub const GAME_SWITCH_API: u32 = 1;
/// At least this long between two uploads.
pub const GAP_MS: u64 = 2_000;
/// How long the game's autosave (no inputs, validable="0") waits for a full copy of the same run.
pub const WEAK_HOLD_MS: u64 = 20_000;
/// Retry delays after a transient failure (network, 5xx, 429); after the last one the job fails. Short at first:
/// TMX's own errors are often gone on the next try (tester report 2026-12-23).
pub const BACKOFF_S: [u64; 7] = [5, 15, 30, 60, 120, 300, 900];
/// Not signed in: the exchange is asked again after this (one page load per exchange, however many replays wait),
/// then less and less often. A sign-in in TM Horizon's browser wakes the replays at once.
pub const SIGNIN_RETRY_S: [u64; 4] = [90, 180, 300, 900];
/// Largest replay handed to the uploader.
pub const MAX_REPLAY: usize = 8 << 20;
const HISTORY_MAX: usize = 100;
const DONE_MAX: usize = 4000;
/// How far ahead a saved time may be before it counts as wrong (small clock corrections happen all the time).
const CLOCK_SLACK_MS: u64 = 5_000;
const MOD_WAIT_S: u64 = 25;

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ------------------------------------------------------------------ sites

/// Exchange host of a game.
pub fn site_of_game(game: &str) -> Option<&'static str> {
    GAMES.contains(&game).then(|| crate::maps::tmx_site(game)).flatten()
}

/// The mod's site code (or a host) -> exchange host.
pub fn site_host(code: &str) -> Option<&'static str> {
    Some(match code.to_ascii_lowercase().as_str() {
        "tmnf" | "tmnf.exchange" => "tmnf.exchange",
        "tmuf" | "tmuf.exchange" => "tmuf.exchange",
        "tmo" | "original.tm-exchange.com" => "original.tm-exchange.com",
        "tms" | "sunrise.tm-exchange.com" => "sunrise.tm-exchange.com",
        "tmn" | "nations.tm-exchange.com" => "nations.tm-exchange.com",
        _ => return None,
    })
}

/// The other Forever exchange. TMUF plays tracks of both (TMNF-X: Nations/Stadium, TMUF-X: United), and
/// TMLoader's TmForever.exe is the same exe for both games, so the client reports "tmnf" in TMUF too.
pub fn other_forever(host: &str) -> Option<&'static str> {
    match host {
        "tmnf.exchange" => Some("tmuf.exchange"),
        "tmuf.exchange" => Some("tmnf.exchange"),
        _ => None,
    }
}

/// TMX's answer when the replay's track is not on that exchange.
pub fn track_not_on_site(detail: &str) -> bool {
    detail.to_ascii_lowercase().contains("could not find a track")
}

pub fn game_of_site(host: &str) -> Option<&'static str> {
    GAMES.iter().copied().find(|g| site_of_game(g) == Some(host))
}

/// Games whose replays come from the 100% TMX mod (the others: replay folder / Horizon Host).
pub fn mod_game(game: &str) -> bool {
    game == "tmnf" || game == "tmuf"
}

// ------------------------------------------------------------------ config + history

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GameCfg {
    pub enabled: bool,
    /// Unix ms when it was switched on: only files written after this count.
    pub since: u64,
    /// Unix ms up to which this game's replay folders and host log were looked at: every replay file written
    /// up to then has been handled (queued, uploaded or skipped). Saved, so after a restart (also a crash or a
    /// power loss, which skip any clean-exit code) the old files are not new again.
    pub scanned: u64,
    /// The switch was turned off from the game (the TMX Upload module of the Horizon Client was switched off, see
    /// `switch_from_game`). Only then may the game turn it on again; any change in TM Horizon clears it.
    pub off_by_game: bool,
}

impl GameCfg {
    /// Files written before this are not looked at: after the switch-on and after the last look.
    pub fn scan_from(&self) -> u64 {
        self.since.max(self.scanned.saturating_add(1))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub at: u64,
    pub game: String,
    pub site: String,
    pub map: String,
    pub time_ms: Option<i64>,
    pub source: String,
    /// "ok" | "refused" | "failed" | "skipped"
    pub result: String,
    pub detail: String,
    pub link: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// The first-enable question was answered.
    pub confirmed: bool,
    pub games: BTreeMap<String, GameCfg>,
    /// Pairing key the 100% TMX mod handed over after Allow (a loopback secret, like the
    /// extension keeps it).
    pub mod_key: String,
    pub history: Vec<HistoryEntry>,
    /// SHA-256 (and "run:<uid>:<ms>") of replays already handled (uploaded, refused or skipped):
    /// never twice.
    pub done: Vec<String>,
    /// Driver logins of the player's own replays, learned from the game's autosaves (Forever
    /// replay folder, see tmxfolder.rs).
    pub logins: Vec<String>,
}

impl Config {
    pub fn enabled(&self, game: &str) -> bool {
        self.games.get(game).is_some_and(|g| g.enabled)
    }
    pub fn any_enabled(&self) -> bool {
        self.games.values().any(|g| g.enabled)
    }
    /// The player turned this game's switch off (not just never on). A Forever replay then never goes to its
    /// exchange, also not as the second try of the other Forever game.
    pub fn switched_off(&self, game: &str) -> bool {
        self.games.get(game).is_some_and(|g| !g.enabled)
    }
    /// Handled before: by file hash or by run (map + time).
    pub fn is_done(&self, sha: &str, bytes: &[u8]) -> bool {
        self.done.iter().any(|d| d == sha) || run_key(bytes).is_some_and(|k| self.done.contains(&k))
    }
    /// A watermark in the future (the PC's clock was ahead once, e.g. after booting another system) would hide every
    /// new replay until that time comes, without a word. Then the last hour is looked at again; what was handled
    /// stays handled (`done`).
    pub fn mend_clock(&mut self, now: u64) -> bool {
        let mut mended = false;
        for g in self.games.values_mut() {
            for t in [&mut g.since, &mut g.scanned] {
                if *t > now + CLOCK_SLACK_MS {
                    *t = now.saturating_sub(3_600_000);
                    mended = true;
                }
            }
        }
        mended
    }
    /// Moves the folder watermark of `game` forward (never back).
    pub fn mark_scanned(&mut self, game: &str, upto: u64) -> bool {
        match self.games.get_mut(game) {
            Some(g) if g.enabled && upto > g.scanned => {
                g.scanned = upto;
                true
            }
            _ => false,
        }
    }
    pub fn add_history(&mut self, h: HistoryEntry) {
        self.history.insert(0, h);
        self.history.truncate(HISTORY_MAX);
    }
    /// Marks a job's replay handled: by file hash and by run (map + time).
    pub fn mark_job_done(&mut self, j: &Job) {
        self.mark_done(&j.sha);
        if let Some(k) = run_key(&j.bytes) {
            self.mark_done(&k);
        }
    }
    pub fn mark_done(&mut self, sha: &str) {
        if !sha.is_empty() && !self.done.iter().any(|d| d == sha) {
            self.done.push(sha.into());
            if self.done.len() > DONE_MAX {
                let cut = self.done.len() - DONE_MAX;
                self.done.drain(..cut);
            }
        }
    }
}

/// How the config file was found at start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CfgState {
    /// No file: first start.
    Fresh,
    Loaded,
    /// The file was missing or damaged, the copy of the save before it was fine.
    Backup,
    /// File and copy damaged (e.g. a power loss while the disk cached the write): every switch is off.
    Damaged,
}

/// `tmx-upload.json.bak`: the file as it was before the last save.
pub fn backup_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".bak");
    PathBuf::from(s)
}

fn read_config(path: &Path) -> Result<Option<Config>, ()> {
    match std::fs::read(path) {
        Ok(b) => serde_json::from_slice(&b).map(Some).map_err(|_| ()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(()),
    }
}

/// Reads the config. A damaged file never turns into "every replay is new": the copy of the previous save is
/// used, and when that is damaged too, everything starts switched off (the player turns it on again, which only
/// counts replays from then on).
pub fn load_config_checked(path: &Path) -> (Config, CfgState) {
    let main = read_config(path);
    if let Ok(Some(c)) = main {
        return (c, CfgState::Loaded);
    }
    match (main, read_config(&backup_path(path))) {
        (_, Ok(Some(c))) => (c, CfgState::Backup),
        (Ok(None), Ok(None)) => (Config::default(), CfgState::Fresh),
        _ => (Config::default(), CfgState::Damaged),
    }
}

pub fn load_config(path: &Path) -> Config {
    load_config_checked(path).0
}

/// Writes the config right away on every change (there is no save at exit: a crash or a power loss would skip
/// it). The previous file becomes `.bak` first, then the new one is written to a temporary file, flushed to
/// disk and renamed into place (fsx::write). Whatever moment the power goes, one of the two files is whole.
pub fn save_config(path: &Path, c: &Config) -> Result<(), String> {
    let s = serde_json::to_vec_pretty(c).map_err(|e| e.to_string())?;
    if crate::fsx::is_file(path) {
        let _ = std::fs::rename(path, backup_path(path));
    }
    crate::fsx::write(path, &s)
}

pub fn sha256(b: &[u8]) -> String {
    hex::encode(Sha256::digest(b))
}

// ------------------------------------------------------------------ replay header

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReplayMeta {
    pub uid: Option<String>,
    pub best_ms: Option<i64>,
    /// Header `validable` (TMX refuses replays the game marks as not validable, e.g. several
    /// ghosts of a network race). None = not in the header.
    pub validable: Option<bool>,
}

fn xml_attr(xml: &str, tag: &str, name: &str) -> Option<String> {
    let start = xml.find(&format!("<{tag}"))?;
    let end = xml[start..].find('>').map(|e| start + e)?;
    let t = &xml[start..end];
    let key = format!(" {name}=\"");
    let i = t.find(&key)? + key.len();
    let v = &t[i..];
    Some(v[..v.find('"')?].to_string())
}

/// Reads the replay header's XML (`<header type="replay" ...><challenge uid=.../><times
/// best=... validable=.../>`). Only the first 64 KiB are looked at.
pub fn replay_meta(bytes: &[u8]) -> ReplayMeta {
    let head = &bytes[..bytes.len().min(64 * 1024)];
    let text = String::from_utf8_lossy(head);
    let Some(h) = text.find("<header type=\"replay\"") else { return ReplayMeta::default() };
    let xml = &text[h..];
    let xml = match xml.find("</header>") {
        Some(e) => &xml[..e + 9],
        None => xml,
    };
    ReplayMeta {
        uid: xml_attr(xml, "challenge", "uid"),
        best_ms: xml_attr(xml, "times", "best").and_then(|v| v.parse().ok()).filter(|v: &i64| *v >= 0),
        validable: xml_attr(xml, "times", "validable").map(|v| v == "1"),
    }
}

/// "A01(00'25''12).Replay.Gbx" -> "A01(00'25''12)".
pub fn display_name(file_name: &str) -> String {
    let l = file_name.to_ascii_lowercase();
    let stem = if l.ends_with(".replay.gbx") { &file_name[..file_name.len() - 11] } else { file_name };
    stem.to_string()
}

/// The map's name in the replay header's XML (`<challenge uid=... name=...>`), format codes removed.
fn replay_map_name(bytes: &[u8]) -> Option<String> {
    let head = &bytes[..bytes.len().min(64 * 1024)];
    let text = String::from_utf8_lossy(head);
    let h = text.find("<header type=\"replay\"")?;
    let xml = &text[h..];
    let xml = match xml.find("</header>") {
        Some(e) => &xml[..e + 9],
        None => xml,
    };
    let name = crate::serverquery::strip_format(&xml_attr(xml, "challenge", "name")?);
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// The file name and shown name a replay goes to TMX with: the way the game saves a replay,
/// "PS-Short-Desert 2(01'14''76)", from the map name and time in its header. An autosave's own name
/// ("Kiemmas_$nPS-Short-Desert 2", a tester's report 2026-12-01) is only kept when the header has no
/// map name or no time.
pub fn upload_names(file_name: &str, bytes: &[u8], time_ms: Option<i64>) -> (String, String) {
    let time = time_ms.filter(|t| *t > 0).or(replay_meta(bytes).best_ms).filter(|t| *t > 0);
    if let (Some(map), Some(t)) = (replay_map_name(bytes), time) {
        let cs = t / 10;
        let shown = format!("{map}({:02}'{:02}''{:02})", cs / 6000, (cs / 100) % 60, cs % 100);
        let file: String = shown.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
        return (format!("{file}.Replay.Gbx"), shown);
    }
    let shown = crate::serverquery::strip_format(&display_name(file_name));
    (file_name.to_string(), shown)
}

// ------------------------------------------------------------------ queue

#[derive(Debug, Clone, PartialEq)]
pub enum ModRef {
    None,
    /// (port, job id): /v1/result is posted once.
    Bridge { port: u16, id: String, told: bool },
}

#[derive(Debug, Clone)]
pub struct Job {
    pub id: u64,
    pub game: String,
    pub site: String,
    pub map: String,
    pub time_ms: Option<i64>,
    /// "mod" | "folder" | "host" | "manual"
    pub source: String,
    pub file_name: String,
    pub bytes: Arc<Vec<u8>>,
    pub sha: String,
    /// "waiting" | "uploading" | "retry" | "signin"
    pub state: String,
    pub attempts: u32,
    pub due_ms: u64,
    pub detail: Option<String>,
    /// Unix ms when the job was queued (the saved queue drops old ones).
    pub created_ms: u64,
    pub mod_ref: ModRef,
}

/// What one upload attempt came to.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Done { link: Option<String>, track: Option<String> },
    /// TMX said no (slower than the record, wrong track, invalid replay): final, no retry.
    Refused(String),
    /// Network, timeout, 5xx, 429: retried with backoff.
    Retry(String),
    /// Not signed in to that exchange in the embedded browser.
    SignIn,
}

#[derive(Debug, Default)]
pub struct Queue {
    pub jobs: Vec<Job>,
    pub last_upload_ms: u64,
    next_id: u64,
    /// Exchanges that answered "signed out", and how often in a row.
    signed_out: BTreeMap<String, u32>,
}

/// Same run (map + time) whatever the file: the copy the 100% TMX mod offers and the one in the
/// replay folder are different byte streams for the uploader but one run.
pub fn run_key(bytes: &[u8]) -> Option<String> {
    let m = replay_meta(bytes);
    Some(format!("run:{}:{}", m.uid?, m.best_ms?))
}

/// The header says validable="0" (the game's autosave on Original, Sunrise and ESWC).
fn weak_copy(bytes: &[u8]) -> bool {
    replay_meta(bytes).validable == Some(false)
}

impl Queue {
    /// Adds a job unless the same replay is already queued. Returns its id.
    pub fn push(&mut self, mut job: Job, now: u64) -> Option<u64> {
        if !job.sha.is_empty() && self.jobs.iter().any(|j| j.sha == job.sha) {
            return None;
        }
        if let Some(k) = run_key(&job.bytes) {
            if let Some(e) = self.jobs.iter_mut().find(|j| run_key(&j.bytes).as_deref() == Some(k.as_str())) {
                // The game's autosave (validable="0") and a full copy of the same run (validable="1", e.g. the
                // one Legacy Essentials or Horizon save in My Replays) can both turn up. TMX may refuse the first
                // and takes the second: the second goes out instead, unless the first is on its way already.
                if e.state != "uploading" && weak_copy(&e.bytes) && !weak_copy(&job.bytes) {
                    e.bytes = job.bytes;
                    e.sha = job.sha;
                    e.file_name = job.file_name;
                    e.source = job.source;
                    return Some(e.id);
                }
                return None;
            }
        }
        self.next_id += 1;
        job.id = self.next_id;
        job.created_ms = now;
        job.due_ms = now;
        job.state = "waiting".into();
        self.jobs.push(job);
        Some(self.next_id)
    }

    /// Index of the job to upload now: max one at a time, >= GAP_MS after the last upload, the
    /// oldest due job first.
    pub fn next_due(&self, now: u64) -> Option<usize> {
        if self.jobs.iter().any(|j| j.state == "uploading") || now < self.last_upload_ms + GAP_MS {
            return None;
        }
        // A not-validable autosave waits WEAK_HOLD_MS: the mod's full copy of the same run (with the
        // inputs, written a few seconds after the finish) replaces it in push() and goes instead.
        self.jobs
            .iter()
            .enumerate()
            .filter(|(_, j)| j.due_ms <= now && !(now < j.created_ms + WEAK_HOLD_MS && weak_copy(&j.bytes)))
            // A new replay goes before the ones that already had a try.
            .min_by_key(|(_, j)| (j.state != "waiting", j.due_ms, j.id))
            .map(|(i, _)| i)
    }

    pub fn next_id(&self) -> u64 {
        self.next_id
    }

    /// Puts back jobs read from the saved queue.
    pub fn restore(&mut self, jobs: Vec<Job>, next_id: u64) {
        self.next_id = self.next_id.max(next_id);
        self.jobs = jobs;
    }

    /// Applies an outcome to job `id`. Returns the history entry when the job is finished (it is
    /// then removed), None while it stays queued (retry, sign-in).
    pub fn apply(&mut self, id: u64, out: Outcome, now: u64) -> Option<HistoryEntry> {
        let i = self.jobs.iter().position(|j| j.id == id)?;
        self.last_upload_ms = now;
        let site = self.jobs[i].site.clone();
        if out == Outcome::SignIn {
            // One question per exchange, not one per replay: every replay of it waits for the same next look
            // (before, each one asked TMX every 90 s, up to about a thousand page loads a day here).
            let n = self.signed_out.entry(site.clone()).or_default();
            let wait = SIGNIN_RETRY_S[(*n as usize).min(SIGNIN_RETRY_S.len() - 1)];
            *n = n.saturating_add(1);
            for j in self.jobs.iter_mut().filter(|j| j.site == site && (j.id == id || j.state != "uploading")) {
                j.state = "signin".into();
                j.detail = Some(format!("Sign in to {site} in TM Horizon's browser"));
                j.due_ms = now + wait * 1000;
                j.attempts = 0;
            }
            return None;
        }
        if !matches!(out, Outcome::Retry(_)) {
            self.signed_out.remove(&site);
        }
        let (result, detail, link) = {
            let j = &mut self.jobs[i];
            match out {
                Outcome::Done { link, track } => ("ok", format!("Uploaded{}", track.map(|t| format!(" to {t}")).unwrap_or_default()), link),
                Outcome::Refused(d) => ("refused", d, None),
                Outcome::SignIn => return None, // handled above
                Outcome::Retry(d) => {
                    j.attempts += 1;
                    if let Some(s) = BACKOFF_S.get(j.attempts as usize - 1) {
                        j.state = "retry".into();
                        j.detail = Some(d);
                        j.due_ms = now + s * 1000;
                        return None;
                    }
                    ("failed", format!("Gave up after {} tries: {d}", j.attempts), None)
                }
            }
        };
        let j = self.jobs.remove(i);
        Some(history_of(&j, result, &detail, link, now))
    }

    /// The user signed in to `site` (None: asked to retry all): its waiting jobs go now.
    pub fn wake_signin(&mut self, site: Option<&str>, now: u64) {
        let hit = |s: &str| site.is_none_or(|x| x == s);
        self.signed_out.retain(|s, _| !hit(s));
        for j in self.jobs.iter_mut().filter(|j| j.state == "signin" && hit(&j.site)) {
            j.due_ms = now;
        }
    }
}

pub fn history_of(j: &Job, result: &str, detail: &str, link: Option<String>, now: u64) -> HistoryEntry {
    HistoryEntry {
        at: now,
        game: j.game.clone(),
        site: j.site.clone(),
        map: j.map.clone(),
        time_ms: j.time_ms,
        source: j.source.clone(),
        result: result.into(),
        detail: detail.into(),
        link,
    }
}

// ------------------------------------------------------------------ the uploader's answer

/// What the upload script in the webview reports (status codes and the track, nothing else).
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Raw {
    /// "token" (GET /replayupload), "upload" (POST /api/replays/upload) or "error" (fetch threw).
    pub stage: String,
    pub status: Option<u16>,
    pub no_token: bool,
    pub ok: bool,
    pub track_id: Option<i64>,
    pub track_name: Option<String>,
    pub detail: Option<String>,
}

/// Raw answer -> outcome. Signed out, TMX answers /replayupload with 401 (the page still carries
/// an antiforgery token, so the token alone says nothing).
pub fn classify(host: &str, r: &Raw) -> Outcome {
    let st = r.status.unwrap_or(0);
    let transient = |what: &str| Outcome::Retry(format!("{what} ({})", if st == 0 { "no answer".to_string() } else { st.to_string() }));
    match r.stage.as_str() {
        "token" => match st {
            401 | 403 => Outcome::SignIn,
            200 if r.no_token => Outcome::SignIn,
            200 => Outcome::Retry("Upload page without a form".into()),
            _ => transient("TMX upload page did not load"),
        },
        "upload" if r.ok => Outcome::Done {
            link: r.track_id.map(|id| format!("https://{host}/trackshow/{id}")),
            track: r.track_name.clone().filter(|t| !t.is_empty()),
        },
        "upload" => match st {
            // The upload page was just there, so the sign-in is fine and TMX itself said no: said as such and tried
            // again, not "sign in" (that waited without a word although the player was signed in).
            401 | 403 => transient(r.detail.as_deref().filter(|d| !d.trim().is_empty()).unwrap_or("TMX did not take the upload")),
            408 | 429 | 0 => transient("TMX busy"),
            s if s >= 500 => transient("TMX error"),
            _ => Outcome::Refused(r.detail.clone().filter(|d| !d.trim().is_empty()).unwrap_or_else(|| format!("TMX refused the replay ({st})"))),
        },
        _ => Outcome::Retry(r.detail.clone().unwrap_or_else(|| "Upload did not run".into())),
    }
}

pub trait Uploader: Send + Sync {
    /// Uploads on https://<host> (or the test origin) and returns the script's report.
    fn upload(&self, host: &str, file_name: &str, bytes: &[u8]) -> Result<Raw, String>;
    /// Only the sign-in check (GET /replayupload), no upload.
    fn check(&self, host: &str) -> Result<Raw, String>;
}

/// The script run inside the hidden webview on https://<host>/. Reports back by navigating to
/// `tmhub-upload:<nonce>#<json>`, which the webview's navigation handler catches and cancels.
pub fn upload_script(nonce: &str, file_name: &str, bytes_b64: Option<&str>) -> String {
    let name = serde_json::to_string(file_name).unwrap_or_else(|_| "\"replay.Replay.Gbx\"".into());
    let data = bytes_b64.map(|b| format!("\"{b}\"")).unwrap_or_else(|| "null".into());
    format!(
        r#"(async () => {{
  const N = "{nonce}", NAME = {name}, B64 = {data};
  const send = (o) => {{ location.href = 'tmhub-upload:' + N + '#' + encodeURIComponent(JSON.stringify(o)); }};
  try {{
    const page = await fetch('/replayupload', {{ credentials: 'include', cache: 'no-store' }});
    const html = page.ok ? await page.text() : '';
    const m = html.match(/data-antiforgery="([^"]+)"/i);
    if (!page.ok || !m || B64 === null) return send({{ stage: 'token', status: page.status, noToken: !m }});
    const bin = atob(B64), bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    const form = new FormData();
    form.append('file', new Blob([bytes], {{ type: 'application/octet-stream' }}), NAME);
    form.append('__RequestVerificationToken', m[1]);
    const res = await fetch('/api/replays/upload', {{ method: 'POST', body: form, credentials: 'include' }});
    let p = null;
    try {{ p = await res.json(); }} catch (e) {{ p = null; }}
    const t = p && p.Track;
    const d = p && (p.detail || p.title || p.message || p.Message);
    send({{ stage: 'upload', status: res.status, ok: !!t, trackId: t ? (t.TrackId ?? t.TrackID ?? null) : null,
           trackName: t ? (t.TrackName || null) : null, detail: d ? String(d).slice(0, 300) : null }});
  }} catch (e) {{
    send({{ stage: 'error', detail: String((e && e.message) || e).slice(0, 300) }});
  }}
}})();"#
    )
}

// ------------------------------------------------------------------ the 100% TMX mod

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ModJob {
    pub id: String,
    pub site: String,
    pub track_id: i64,
    pub map_name: String,
    pub file_name: String,
    pub time_ms: i64,
    pub verified: bool,
}

#[derive(Debug, PartialEq)]
pub enum Next {
    Job(ModJob),
    Empty,
    Unauthorized,
}

/// Parses /v1/next's body: {"ok":true,"upload":{...}|null}.
pub fn parse_next(body: &str) -> Result<Option<ModJob>, String> {
    #[derive(Deserialize)]
    struct R {
        upload: Option<ModJob>,
    }
    let r: R = serde_json::from_str(body).map_err(|e| e.to_string())?;
    Ok(r.upload.filter(|j| !j.id.is_empty()))
}

/// Client of the mod's bridge (plain HTTP on 127.0.0.1).
pub struct ModClient {
    pub ports: Vec<u16>,
    agent: ureq::Agent,
    long: ureq::Agent,
}

impl Default for ModClient {
    fn default() -> Self {
        Self::new(MOD_PORTS.to_vec())
    }
}

impl ModClient {
    pub fn new(ports: Vec<u16>) -> Self {
        let mk = |read: u64| ureq::AgentBuilder::new().timeout_connect(Duration::from_millis(800)).timeout_read(Duration::from_secs(read)).timeout_write(Duration::from_secs(10)).build();
        ModClient { ports, agent: mk(15), long: mk(MOD_WAIT_S + 15) }
    }
    fn url(port: u16, path: &str) -> String {
        format!("http://127.0.0.1:{port}{path}")
    }
    /// First port with the mod: (port, mod version).
    pub fn find(&self) -> Option<(u16, Option<String>)> {
        for &p in &self.ports {
            let Ok(r) = self.agent.get(&Self::url(p, "/v1/ping")).call() else { continue };
            let Ok(v) = r.into_json::<serde_json::Value>() else { continue };
            if v.get("ok").and_then(|o| o.as_bool()) == Some(true) {
                return Some((p, v.get("mod").and_then(|m| m.as_str()).map(String::from)));
            }
        }
        None
    }
    /// Asks for the key; Some(key) once the player allowed it in the game.
    pub fn pair(&self, port: u16) -> Result<Option<String>, String> {
        let v: serde_json::Value = self.agent.post(&Self::url(port, "/v1/pair")).call().map_err(|e| e.to_string())?.into_json().map_err(|e| e.to_string())?;
        Ok(v.get("key").and_then(|k| k.as_str()).filter(|k| !k.is_empty()).map(String::from))
    }
    pub fn next(&self, port: u16, key: &str, wait: u64) -> Result<Next, String> {
        match self.long.get(&Self::url(port, &format!("/v1/next?wait={wait}"))).set("X-TMX-Key", key).call() {
            Ok(r) => Ok(parse_next(&r.into_string().map_err(|e| e.to_string())?)?.map(Next::Job).unwrap_or(Next::Empty)),
            Err(ureq::Error::Status(401, _)) => Ok(Next::Unauthorized),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn file(&self, port: u16, key: &str, id: &str) -> Result<Vec<u8>, String> {
        let id = url::form_urlencoded::byte_serialize(id.as_bytes()).collect::<String>();
        let r = self.agent.get(&Self::url(port, &format!("/v1/file?id={id}"))).set("X-TMX-Key", key).call().map_err(|e| e.to_string())?;
        let mut b = Vec::new();
        r.into_reader().take(MAX_REPLAY as u64 + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
        if b.len() > MAX_REPLAY {
            return Err("replay too large".into());
        }
        Ok(b)
    }
    pub fn result(&self, port: u16, key: &str, id: &str, ok: bool, detail: &str) -> Result<(), String> {
        self.agent
            .post(&Self::url(port, "/v1/result"))
            .set("X-TMX-Key", key)
            .send_json(serde_json::json!({ "id": id, "ok": ok, "detail": detail }))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

// ------------------------------------------------------------------ replay folders + host log

/// Folders watched for a legacy game: `<install>\GameData\Tracks\Replays`, its Autosaves and My Replays (where
/// ESWC Autosave 1.2.0 saves Sunrise and Original personal bests, and where "Save replay" puts them).
pub fn watch_dirs(install: &Path) -> Vec<PathBuf> {
    let r = install.join("GameData").join("Tracks").join("Replays");
    vec![r.join("Autosaves"), r.clone(), r.join("My Replays")]
}

/// A game's folders, each once and never a blocked one, in the given order.
pub fn copies_of(dirs: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    dirs.filter(|d| !crate::fsx::blocked(d) && seen.insert(crate::fsx::norm(d))).collect()
}

/// The game whose install folder holds `path` (manual uploads: the picker may still show another game).
pub fn game_for_path(folders: &BTreeMap<String, Vec<PathBuf>>, path: &Path) -> Option<String> {
    folders.iter().find(|(_, dirs)| dirs.iter().any(|d| crate::fsx::is_inside(path, d))).map(|(g, _)| g.clone())
}

/// New replay files in `dirs`: written after `since_ms`, not seen before, at least 2 s old (so
/// the game has finished writing). `seen` keys are path|mtime|size.
pub fn scan_new(dirs: &[PathBuf], since_ms: u64, now: u64, seen: &mut HashSet<String>) -> Vec<PathBuf> {
    let mut out = vec![];
    for d in dirs {
        for e in crate::fsx::list(d) {
            if !e.is_file || crate::maps::gbx_kind(&e.name) != Some(crate::maps::GbxKind::Replay) {
                continue;
            }
            let Some(m) = e.modified.and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64) else { continue };
            if m < since_ms || m + 2_000 > now {
                continue;
            }
            let size = std::fs::metadata(&e.path).map(|m| m.len()).unwrap_or(0);
            if seen.insert(seen_key(&e.path, m, size)) {
                out.push(e.path);
            }
        }
    }
    out
}

fn seen_key(path: &Path, mtime_ms: u64, size: u64) -> String {
    format!("{}|{mtime_ms}|{size}", crate::fsx::norm(path))
}

/// How long a replay that cannot be read yet is tried again (the game may still hold the file).
const UNREADABLE_RETRY_MS: u64 = 120_000;
const NOT_READABLE: &str = "Replay not readable";

/// REPLAY_SAVED lines of a Horizon Host log: `... event: replay saved by <source>: <path>`.
pub fn parse_host_events(text: &str) -> Vec<(String, String)> {
    const K: &str = "event: replay saved by ";
    text.lines()
        .filter_map(|l| {
            let rest = &l[l.find(K)? + K.len()..];
            let (src, path) = rest.split_once(": ")?;
            let path = path.trim();
            (!path.is_empty()).then(|| (src.trim().to_string(), path.to_string()))
        })
        .collect()
}

/// Newest host log of a legacy game install.
pub fn host_log(install: &Path) -> Option<PathBuf> {
    crate::fsx::list(&install.join("horizon").join("logs"))
        .into_iter()
        .filter(|e| e.is_file && e.name.to_ascii_lowercase().ends_with(".log"))
        .max_by_key(|e| e.modified)
        .map(|e| e.path)
}

// ------------------------------------------------------------------ handover endpoint

/// JSON of `GET /v1/uploader`.
pub fn handover_json(version: &str, uploading: bool, sites: &[String], last: Option<&HistoryEntry>) -> String {
    serde_json::json!({
        "app": "tm-horizon",
        "version": version,
        "uploading": uploading,
        "sites": sites,
        // The game may switch its own game's upload off over the client bridge (POST /v1/upload/switch, 0.5.8).
        // The TMX Upload module only sends it to a TM Horizon that says so; older ones get the old hint.
        "gameSwitch": GAME_SWITCH_API,
        "last": last.map(|h| serde_json::json!({ "at": h.at, "map": h.map, "site": h.site, "ok": h.result == "ok", "result": h.result, "detail": h.detail, "link": h.link })),
    })
    .to_string()
}

/// The handover answer for a config: the exchanges whose switch is on; no last upload while every switch is off.
pub fn handover_of(c: &Config) -> String {
    let sites: Vec<String> = GAMES.iter().filter(|g| c.enabled(g)).filter_map(|g| site_of_game(g)).map(String::from).collect();
    let on = c.any_enabled();
    handover_json(env!("CARGO_PKG_VERSION"), on, &sites, c.history.iter().find(|h| h.result != "skipped").filter(|_| on))
}

fn http(status: u16, body: &str) -> String {
    let reason = match status {
        200 => "OK",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Error",
    };
    // No Access-Control-Allow-Origin: the extension asks from its background (host permission),
    // web pages have no business reading this.
    format!("HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}", body.len())
}

/// Answers one request. Host must be loopback (a DNS-rebound page carries its own domain).
pub fn handover_answer(request: &str, body: &dyn Fn() -> String) -> String {
    let mut lines = request.split("\r\n");
    let first = lines.next().unwrap_or("");
    let host = lines.find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("host")).map(|(_, v)| v.trim().to_ascii_lowercase())).unwrap_or_default();
    let host_name = host.rsplit_once(':').map(|(h, _)| h).unwrap_or(&host);
    if host_name != "127.0.0.1" && host_name != "localhost" {
        return http(403, r#"{"ok":false}"#);
    }
    let mut parts = first.split(' ');
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let path = target.split('?').next().unwrap_or("");
    if method == "GET" && path == "/v1/uploader" {
        http(200, &body())
    } else {
        http(404, r#"{"ok":false}"#)
    }
}

pub struct Handover {
    pub port: u16,
    stop: Arc<AtomicBool>,
}

impl Drop for Handover {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Handover {
    /// Listens on the first free port of `ports` (loopback only).
    pub fn start(ports: &[u16], body: Arc<dyn Fn() -> String + Send + Sync>) -> Result<Handover, String> {
        let (listener, port) = ports.iter().find_map(|&p| TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p))).ok_or("no free port for the handover endpoint")?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        std::thread::spawn(move || {
            while !s2.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((c, _)) => {
                        let b = body.clone();
                        std::thread::spawn(move || serve_one(c, &*b));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(150)),
                }
            }
        });
        Ok(Handover { port, stop })
    }
}

fn serve_one(mut c: TcpStream, body: &dyn Fn() -> String) {
    let _ = c.set_nonblocking(false);
    let _ = c.set_read_timeout(Some(Duration::from_secs(3)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 2048];
    while buf.len() < 16 * 1024 && !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        match c.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    let answer = handover_answer(&String::from_utf8_lossy(&buf), body);
    let _ = c.write_all(answer.as_bytes());
    let _ = c.shutdown(std::net::Shutdown::Both);
}

// ------------------------------------------------------------------ the service

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    pub game: String,
    pub site: String,
    pub enabled: bool,
    /// Off because the game's TMX Upload module was switched off.
    pub off_by_game: bool,
    pub source: String,
    pub folder: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeView {
    pub state: String,
    pub r#mod: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    pub id: u64,
    pub game: String,
    pub site: String,
    pub map: String,
    pub time_ms: Option<i64>,
    pub source: String,
    pub state: String,
    pub attempts: u32,
    pub next_in_secs: Option<u64>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub games: Vec<GameView>,
    pub confirmed: bool,
    pub bridge: BridgeView,
    pub handover_port: Option<u16>,
    pub signin: Vec<String>,
    pub queue: Vec<JobView>,
    pub history: Vec<HistoryEntry>,
}

#[derive(Default)]
pub struct Inner {
    pub cfg: Config,
    pub queue: Queue,
    pub bridge_state: String,
    pub bridge_mod: Option<String>,
    pub signin: BTreeSet<String>,
    pub handover: Option<Handover>,
    /// Folder entries already looked at (path|mtime|size).
    pub seen: HashSet<String>,
    /// Host log -> bytes already read.
    pub log_pos: HashMap<String, u64>,
    /// Mod job ids taken from the bridge (it keeps offering a job until /v1/result).
    pub pulled: HashSet<String>,
    /// Folders per game, for the UI and the watcher: every copy of a legacy game (the one Play starts first,
    /// separate installations too), the shared replay folder of TMNF / TMUF.
    pub folders: BTreeMap<String, Vec<PathBuf>>,
}

pub struct Service {
    pub cfg_path: PathBuf,
    /// Saved queue (tmxqueue.rs) and the copies of the waiting replays.
    pub queue_path: PathBuf,
    pub cache_dir: PathBuf,
    pub inner: Mutex<Inner>,
}

impl Service {
    /// Config and queue in the same folder (tests).
    pub fn new(config_dir: &Path) -> Self {
        Self::with_dirs(config_dir, &config_dir.join("tmx-upload"))
    }

    /// `config_dir`: tmx-upload.json. `data_dir`: queue.json and the cache folder (the saved queue is read
    /// back here: jobs that were waiting continue).
    pub fn with_dirs(config_dir: &Path, data_dir: &Path) -> Self {
        let cfg_path = config_dir.join("tmx-upload.json");
        let (queue_path, cache_dir) = (data_dir.join("queue.json"), data_dir.join("cache"));
        let (mut cfg, state) = load_config_checked(&cfg_path);
        let now = now_ms();
        if matches!(state, CfgState::Backup | CfgState::Damaged) {
            // Keep the broken file for a bug report, and out of the way: the save below must not turn it into the
            // backup copy (the good copy stays the backup).
            let mut keep = cfg_path.as_os_str().to_owned();
            keep.push(".damaged");
            if std::fs::copy(&cfg_path, PathBuf::from(keep)).is_ok() && state == CfgState::Backup {
                let _ = std::fs::remove_file(&cfg_path);
            }
        }
        if state == CfgState::Damaged {
            cfg.add_history(HistoryEntry {
                at: now,
                game: String::new(),
                site: String::new(),
                map: "Upload settings".into(),
                time_ms: None,
                source: "settings".into(),
                result: "skipped".into(),
                detail: DAMAGED.into(),
                link: None,
            });
        }
        let mut r = crate::tmxqueue::load(&queue_path, &cache_dir, now);
        let mut inner = Inner { bridge_state: "off".into(), ..Default::default() };
        for d in &r.dropped {
            cfg.add_history(HistoryEntry { at: now, game: d.game.clone(), site: d.site.clone(), map: d.map.clone(), time_ms: d.time_ms, source: d.source.clone(), result: "skipped".into(), detail: d.why.clone(), link: None });
        }
        // Saved jobs of a game whose switch is off now (switched off, or the settings were damaged) are dropped
        // like at the switch-off; the ones handled already (the crash came between the history and the queue
        // file) go silently.
        let (keep, gone): (Vec<Job>, Vec<Job>) = std::mem::take(&mut r.jobs).into_iter().partition(|j| j.source == "manual" || (cfg.enabled(&j.game) && !cfg.is_done(&j.sha, &j.bytes)));
        let off_lines: Vec<HistoryEntry> = gone.iter().filter(|j| !cfg.is_done(&j.sha, &j.bytes)).map(|j| history_of(j, "skipped", SWITCHED_OFF, None, now)).collect();
        for h in off_lines {
            cfg.add_history(h);
        }
        // The mod keeps offering a job until its /v1/result: don't take it a second time.
        for j in &keep {
            if let ModRef::Bridge { id, told: false, .. } = &j.mod_ref {
                inner.pulled.insert(id.clone());
            }
        }
        inner.queue.restore(keep, r.next_id);
        inner.cfg = cfg;
        let s = Service { cfg_path, queue_path, cache_dir, inner: Mutex::new(inner) };
        if !r.dropped.is_empty() || !gone.is_empty() || matches!(state, CfgState::Backup | CfgState::Damaged) {
            s.save(&s.inner.lock().unwrap());
        }
        s
    }

    pub fn save(&self, i: &Inner) {
        let _ = save_config(&self.cfg_path, &i.cfg);
        if let Err(e) = crate::tmxqueue::save(&self.queue_path, &self.cache_dir, &i.queue) {
            eprintln!("tmx upload queue not saved: {e}");
        }
    }

    pub fn status(&self) -> Status {
        let i = self.inner.lock().unwrap();
        status_of(&i, now_ms())
    }

    /// Queues a replay file (folder, host or manual). Skips with a history line when it can't go.
    pub fn enqueue_file(&self, game: &str, path: &Path, source: &str, time_hint: Option<i64>) -> Result<(), String> {
        let bytes = crate::fsx::read_bytes_prefix(path, MAX_REPLAY + 1).ok_or(NOT_READABLE)?;
        let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "replay.Replay.Gbx".into());
        self.enqueue_bytes(game, &file_name, bytes, source, time_hint)
    }

    /// Same for a replay that is already read.
    pub fn enqueue_bytes(&self, game: &str, file_name: &str, bytes: Vec<u8>, source: &str, time_hint: Option<i64>) -> Result<(), String> {
        let site = site_of_game(game).ok_or("No TMX site for this game")?;
        // Before upload_names: that may build another name from the header.
        if is_tmvs_copy(file_name) {
            return Err(TMVS_COPY.into());
        }
        if bytes.len() > MAX_REPLAY {
            return Err("Replay too large".into());
        }
        let manual = source == "manual";
        // Switched off: no TMX lookup either. admit() checks again under the lock (the switch may go off meanwhile).
        if !manual && !self.inner.lock().unwrap().cfg.enabled(game) {
            return Err(SWITCHED_OFF.into());
        }
        let skip_unlisted = !manual && unlisted_own_run(site, &bytes, &live_lookup);
        let mut i = self.inner.lock().unwrap();
        let (file_name, shown) = upload_names(file_name, &bytes, time_hint);
        let job = make_job(game, site, &file_name, shown, time_hint, source, bytes, ModRef::None);
        if !manual && !i.cfg.enabled(game) {
            return Err(SWITCHED_OFF.into());
        }
        if skip_unlisted {
            if i.cfg.done.iter().any(|d| *d == job.sha) {
                return Ok(());
            }
            i.cfg.mark_job_done(&job);
            i.cfg.add_history(history_of(&job, "skipped", NOT_ON_TMX, None, now_ms()));
            self.save(&i);
            return Ok(());
        }
        admit(&mut i, job, manual, now_ms())?;
        self.save(&i);
        Ok(())
    }
}

impl Service {
    /// A replay found in a folder could not be read just now. scan_new has already marked it as seen, which
    /// would drop it for good (and silently): forget that for two minutes so the next scan tries again.
    /// After that it is noted in the history instead of vanishing. Returns the file's time when it is tried again
    /// (the saved folder watermark must stay below it).
    pub fn unreadable(&self, game: &str, path: &Path, source: &str, now: u64) -> Option<u64> {
        let mut i = self.inner.lock().unwrap();
        let m = crate::fsx::mtime(path).and_then(|m| m.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
        if m + UNREADABLE_RETRY_MS > now {
            let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
            i.seen.remove(&seen_key(path, m, size));
            return Some(m);
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        i.cfg.add_history(HistoryEntry {
            at: now,
            game: game.into(),
            site: site_of_game(game).unwrap_or("").into(),
            map: display_name(&name),
            time_ms: None,
            source: source.into(),
            result: "skipped".into(),
            detail: "The replay file could not be read".into(),
            link: None,
        });
        self.save(&i);
        None
    }

    /// After a pass over `games`' folders at `now`: every file written up to 2 s before (scan_new's rule) has been
    /// handled, except the ones tried again later (`hold`: the oldest of them). Saved at once when the pass found
    /// files (they are queued or noted by now); a pass that found nothing only moves it in memory, the next save
    /// takes it along (no file is waiting below it, so that is safe at any time).
    fn mark_scanned(&self, games: &[&str], now: u64, hold: Option<u64>, found: bool) {
        let upto = now.saturating_sub(2_000).min(hold.map(|h| h.saturating_sub(1)).unwrap_or(u64::MAX));
        let mut i = self.inner.lock().unwrap();
        let mut changed = false;
        for g in games {
            changed |= i.cfg.mark_scanned(g, upto);
        }
        if changed && found {
            self.save(&i);
        }
    }

    /// One pass over the Forever replay folder (`<documents>\TrackMania\Tracks\Replays`) for
    /// TMNF / TMUF players without the 100% TMX mod. Rules: tmxfolder.rs. Returns how many replays
    /// were queued.
    pub fn scan_forever(&self, docs: &Path, now: u64) -> usize {
        let dirs = crate::tmxfolder::forever_dirs(docs);
        let (tmnf_on, tmuf_on, tmnf_off, since, mut seen) = {
            let mut i = self.inner.lock().unwrap();
            i.cfg.mend_clock(now);
            let on = |g: &str| i.cfg.enabled(g);
            // Both games share the folder: from the earliest point either still needs.
            let since = ["tmnf", "tmuf"].iter().filter(|g| on(g)).filter_map(|g| i.cfg.games.get(*g).map(|c| c.scan_from())).min();
            let (a, b) = (on("tmnf"), on("tmuf"));
            let Some(since) = since else { return 0 };
            (a, b, i.cfg.switched_off("tmnf"), since, std::mem::take(&mut i.seen))
        };
        let found = scan_new(&dirs, since, now, &mut seen);
        self.inner.lock().unwrap().seen = seen;
        let any = !found.is_empty();
        let mut hold: Option<u64> = None;
        let mut queued = 0;
        for p in found {
            let Some(bytes) = crate::fsx::read_bytes_prefix(&p, MAX_REPLAY + 1) else {
                if let Some(m) = self.unreadable(if tmnf_on { "tmnf" } else { "tmuf" }, &p, "folder", now) {
                    hold = Some(hold.map_or(m, |h| h.min(m)));
                }
                continue;
            };
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let autosave = crate::tmxfolder::is_autosave(&p);
            let mut mine: BTreeSet<String> = self.inner.lock().unwrap().cfg.logins.iter().cloned().collect();
            if !autosave && mine.is_empty() {
                mine = crate::tmxfolder::learn_logins(&dirs[0]);
            }
            match crate::tmxfolder::decide(autosave, &bytes, &mine, tmnf_on, tmuf_on, tmnf_off) {
                crate::tmxfolder::Decision::Take { game, login } => {
                    if let Some(l) = login {
                        let mut i = self.inner.lock().unwrap();
                        if !i.cfg.logins.contains(&l) && i.cfg.logins.len() < crate::tmxfolder::MAX_LOGINS {
                            i.cfg.logins.push(l);
                            self.save(&i);
                        }
                    }
                    if self.enqueue_bytes(game, &name, bytes, "folder", None).is_ok() {
                        queued += 1;
                    }
                }
                crate::tmxfolder::Decision::Skip(why) => {
                    let game = if tmnf_on { "tmnf" } else { "tmuf" };
                    let meta = replay_meta(&bytes);
                    let mut i = self.inner.lock().unwrap();
                    i.cfg.add_history(HistoryEntry {
                        at: now,
                        game: game.into(),
                        site: site_of_game(game).unwrap_or("").into(),
                        map: display_name(&name),
                        time_ms: meta.best_ms,
                        source: "folder".into(),
                        result: "skipped".into(),
                        detail: why,
                        link: None,
                    });
                    self.save(&i);
                }
            }
        }
        self.mark_scanned(&["tmnf", "tmuf"], now, hold, any);
        queued
    }

    /// One pass over the replay folders and the Horizon Host log of ESWC / Sunrise / Original (folders from the
    /// scan, `Inner::folders`). Returns how many replays were queued.
    pub fn scan_legacy(&self, now: u64) -> usize {
        let (games, folders) = {
            let mut i = self.inner.lock().unwrap();
            i.cfg.mend_clock(now);
            let g: Vec<(String, u64)> = GAMES.iter().filter(|g| !mod_game(g)).filter_map(|g| i.cfg.games.get(*g).filter(|c| c.enabled).map(|c| (g.to_string(), c.scan_from()))).collect();
            (g, i.folders.clone())
        };
        let mut queued = 0;
        for (game, since) in games {
            // Every copy of the game: the player may drive in another one than Play starts here.
            let Some(copies) = folders.get(&game).filter(|c| !c.is_empty()) else { continue };
            let mut found: Vec<(PathBuf, &'static str)> = vec![];
            let mut seen = std::mem::take(&mut self.inner.lock().unwrap().seen);
            let dirs: Vec<PathBuf> = copies.iter().flat_map(|c| watch_dirs(c)).collect();
            for p in scan_new(&dirs, since, now, &mut seen) {
                found.push((p, "folder"));
            }
            self.inner.lock().unwrap().seen = seen;
            // Horizon Host: REPLAY_SAVED lines in its newest log (only new lines; after a restart the replay's
            // own time still has to be past the saved watermark).
            for log in copies.iter().filter_map(|c| host_log(c)) {
                let key = crate::fsx::norm(&log);
                let len = std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
                let pos = self.inner.lock().unwrap().log_pos.get(&key).copied();
                let modified_after = crate::fsx::mtime(&log).and_then(|m| m.duration_since(UNIX_EPOCH).ok()).is_some_and(|d| d.as_millis() as u64 >= since);
                let from = match pos {
                    Some(p) if p <= len => p,
                    // First look at this log: only if it was written after enabling, from the start.
                    _ if modified_after => 0,
                    _ => len,
                };
                if len > from {
                    if let Ok(mut f) = std::fs::File::open(&log) {
                        use std::io::{Seek, SeekFrom};
                        let mut buf = vec![];
                        if f.seek(SeekFrom::Start(from)).is_ok() && f.take(1 << 20).read_to_end(&mut buf).is_ok() {
                            for (_src, path) in parse_host_events(&String::from_utf8_lossy(&buf)) {
                                let p = PathBuf::from(path);
                                let fresh = crate::fsx::mtime(&p).and_then(|m| m.duration_since(UNIX_EPOCH).ok()).is_some_and(|d| d.as_millis() as u64 >= since);
                                if fresh {
                                    found.push((p, "host"));
                                }
                            }
                        }
                    }
                }
                self.inner.lock().unwrap().log_pos.insert(key, len);
            }
            let any = !found.is_empty();
            let mut hold: Option<u64> = None;
            for (p, src) in found {
                match self.enqueue_file(&game, &p, src, None) {
                    Ok(()) => queued += 1,
                    Err(e) if e == NOT_READABLE && src == "folder" => {
                        if let Some(m) = self.unreadable(&game, &p, src, now) {
                            hold = Some(hold.map_or(m, |h| h.min(m)));
                        }
                    }
                    Err(_) => {}
                }
            }
            self.mark_scanned(&[game.as_str()], now, hold, any);
        }
        queued
    }
}

#[allow(clippy::too_many_arguments)]
pub fn make_job(game: &str, site: &str, file_name: &str, map: String, time_ms: Option<i64>, source: &str, bytes: Vec<u8>, mod_ref: ModRef) -> Job {
    let meta = replay_meta(&bytes);
    Job {
        id: 0,
        game: game.into(),
        site: site.into(),
        map,
        time_ms: time_ms.or(meta.best_ms),
        source: source.into(),
        file_name: file_name.into(),
        sha: sha256(&bytes),
        bytes: Arc::new(bytes),
        state: "waiting".into(),
        attempts: 0,
        due_ms: 0,
        detail: None,
        created_ms: 0,
        mod_ref,
    }
}

/// Rules before a job is queued: not handled before (manual uploads may repeat). A header that says
/// validable="0" is NOT a reason to skip: the Original, Sunrise and ESWC autosaves all carry it, also for plain
/// solo runs, and TMX accepts them. TMX decides; its refusal text lands in the history.
/// Automatic sources only queue for a game whose switch is on (checked under the lock, so a switch-off during a
/// folder scan or a TMX lookup still wins). "Upload replay..." by hand is a single explicit upload and needs no switch.
pub fn admit(i: &mut Inner, job: Job, manual: bool, now: u64) -> Result<Option<u64>, String> {
    if is_tmvs_copy(&job.file_name) {
        return Err(TMVS_COPY.into());
    }
    if !manual && !i.cfg.enabled(&job.game) {
        return Err(SWITCHED_OFF.into());
    }
    if !manual && i.cfg.is_done(&job.sha, &job.bytes) {
        return Ok(None);
    }
    Ok(i.queue.push(job, now))
}

const TMVS_COPY: &str = "A smoothed copy made by TMVS for videos, not a run: never uploaded";

/// TMVS writes `<name> (TMVS smooth).Replay.Gbx` (also `(TMVS smooth 2)`, older tests `(TMVS 100Hz)`) next to the
/// original. It is a processed copy for videos and must never reach TMX, not even by hand.
pub fn is_tmvs_copy(file_name: &str) -> bool {
    let n = file_name.to_lowercase();
    n.contains("(tmvs smooth") || n.contains("(tmvs 100hz")
}

const SWITCHED_OFF: &str = "Auto-upload turned off";
const DAMAGED: &str = "The upload settings could not be read (the PC went off while they were saved?). Auto-upload is off: turn it on again, only new replays count.";

/// The replay's driver is the map's author (compared by login).
fn is_own_map_run(bytes: &[u8]) -> bool {
    crate::gbx::replay_head(bytes).is_some_and(|h| match (h.login.as_deref(), h.author.as_deref()) {
        (Some(l), Some(a)) => !l.is_empty() && l.eq_ignore_ascii_case(a),
        _ => false,
    })
}

const NOT_ON_TMX: &str = "Run on your own map, which is not on TMX (validation or test drive)";

/// A run the player drove on their own map whose uid TMX does not know (validation or test drive of an
/// unpublished map). Only then it is skipped: the exchange answers `/api/tracks?uid=` with an empty list.
/// Own maps that are on TMX, other people's maps, other exchanges and a failed lookup all upload as usual
/// (TMX still refuses what it cannot take). Does network: call it without the state lock.
fn unlisted_own_run(host: &str, bytes: &[u8], lookup: &dyn Fn(&str) -> Result<serde_json::Value, String>) -> bool {
    if !matches!(host, "tmnf.exchange" | "tmuf.exchange") || !is_own_map_run(bytes) {
        return false;
    }
    let Some(uid) = crate::gbx::replay_head(bytes).and_then(|h| h.uid).filter(|u| !u.is_empty()) else { return false };
    let q: String = url::form_urlencoded::byte_serialize(uid.as_bytes()).collect();
    match lookup(&format!("https://{host}/api/tracks?uid={q}&fields=TrackId&count=1")) {
        Ok(v) => v["Results"].as_array().is_some_and(|r| r.is_empty()),
        Err(_) => false,
    }
}

fn live_lookup(url: &str) -> Result<serde_json::Value, String> {
    crate::hosting::tmx::polite(|| crate::net::get_json(url))
}

pub fn status_of(i: &Inner, now: u64) -> Status {
    Status {
        games: GAMES
            .iter()
            .map(|g| GameView {
                game: g.to_string(),
                site: site_of_game(g).unwrap_or("").into(),
                enabled: i.cfg.enabled(g),
                off_by_game: i.cfg.games.get(*g).is_some_and(|c| !c.enabled && c.off_by_game),
                source: if mod_game(g) { "mod" } else { "folder" }.into(),
                folder: i.folders.get(*g).and_then(|p| p.first()).map(|p| p.to_string_lossy().into_owned()),
            })
            .collect(),
        confirmed: i.cfg.confirmed,
        bridge: BridgeView { state: i.bridge_state.clone(), r#mod: i.bridge_mod.clone() },
        // The endpoint is up all the time; the extension only hands over while a switch is on.
        handover_port: i.handover.as_ref().filter(|_| i.cfg.any_enabled()).map(|h| h.port),
        signin: i.signin.iter().cloned().collect(),
        queue: i
            .queue
            .jobs
            .iter()
            .map(|j| JobView {
                id: j.id,
                game: j.game.clone(),
                site: j.site.clone(),
                map: j.map.clone(),
                time_ms: j.time_ms,
                source: j.source.clone(),
                state: j.state.clone(),
                attempts: j.attempts,
                next_in_secs: (j.due_ms > now).then(|| (j.due_ms - now).div_ceil(1000)),
                detail: j.detail.clone(),
            })
            .collect(),
        history: i.cfg.history.iter().take(50).cloned().collect(),
    }
}

/// Uploads on `host`; when TMX answers that the track is not there and `host` is a Forever exchange, once more on the
/// other one (2026-11-26: a TMUF-X track driven in TMUF went to TMNF-X, "Could not find a track"). Every other
/// answer, refusals included (Competition Patch rules, slower than the record), stays as it is.
/// Returns the exchange that answered last and its outcome.
/// `alt_ok`: the other exchange may be tried (not when the player switched that game off).
pub fn upload_on_track_site(up: &dyn Uploader, host: String, name: &str, bytes: &[u8], alt_ok: bool) -> (String, Outcome, bool) {
    // Third value: the upload page handed out its form, so the player is signed in there, whatever came after.
    let send = |host: &str| match up.upload(host, name, bytes) {
        Ok(raw) => (classify(host, &raw), raw.stage == "upload"),
        Err(e) => (Outcome::Retry(e), false),
    };
    let (out, signed_in) = send(&host);
    let Outcome::Refused(d) = &out else { return (host, out, signed_in) };
    let Some(alt) = other_forever(&host).filter(|_| alt_ok && track_not_on_site(d)) else { return (host, out, signed_in) };
    let (alt_out, alt_in) = send(alt);
    match &alt_out {
        Outcome::Refused(d2) if track_not_on_site(d2) => (host, out, signed_in),
        _ => (alt.to_string(), alt_out, alt_in),
    }
}

/// What the game shows when a replay has to wait after its first try: (title, text).
pub fn wait_note(j: &Job, first_try: bool, out: &Outcome) -> Option<(&'static str, String)> {
    if !first_try {
        return None;
    }
    match out {
        Outcome::SignIn => Some(("Replay not uploaded yet", format!("Sign in to {} in TM Horizon", j.site))),
        Outcome::Retry(why) => Some(("Replay not uploaded yet", format!("{why}. Trying again"))),
        _ => None,
    }
}

/// Mod job that needs a /v1/result now: (port, id, ok, detail).
pub type Tell = (u16, String, bool, String);

/// One worker step: uploads the next due job with `up`. Returns (did something, mod result to post).
pub fn step(svc: &Service, up: &dyn Uploader) -> (bool, Option<Tell>) {
    let now = now_ms();
    let (id, host, name, bytes, alt_ok, first_try) = {
        let mut i = svc.inner.lock().unwrap();
        let Some(ix) = i.queue.next_due(now) else { return (false, None) };
        // Last check before anything goes out, against the saved state: the game's switch is still on, and the
        // replay was not handled already (a queue restored after a crash, a second copy of a run that went).
        let (manual, off, done, copy) = {
            let j = &i.queue.jobs[ix];
            (j.source == "manual", !i.cfg.enabled(&j.game), i.cfg.is_done(&j.sha, &j.bytes), is_tmvs_copy(&j.file_name) || is_tmvs_copy(&j.map))
        };
        if copy || (!manual && (off || done)) {
            let j = i.queue.jobs.remove(ix);
            if copy {
                // Queued by a version before 0.5.9.
                i.cfg.add_history(history_of(&j, "skipped", TMVS_COPY, None, now));
            }
            let why = if copy { TMVS_COPY.into() } else if off { format!("Auto-upload to {} is off in TM Horizon", j.site) } else { "TM Horizon already has this replay".into() };
            if off && !copy {
                i.cfg.add_history(history_of(&j, "skipped", SWITCHED_OFF, None, now));
            }
            let tell = match &j.mod_ref {
                ModRef::Bridge { port, id, told: false } => {
                    i.pulled.remove(id);
                    Some((*port, id.clone(), false, why))
                }
                _ => None,
            };
            svc.save(&i);
            return (true, tell);
        }
        let switched_off_alt = {
            let site = &i.queue.jobs[ix].site;
            other_forever(site).and_then(game_of_site).is_some_and(|g| i.cfg.switched_off(g))
        };
        let j = &mut i.queue.jobs[ix];
        let first_try = j.state == "waiting" && j.attempts == 0;
        j.state = "uploading".into();
        (j.id, j.site.clone(), j.file_name.clone(), j.bytes.clone(), manual || !switched_off_alt, first_try)
    };
    let (host, out, signed_in) = upload_on_track_site(up, host, &name, &bytes, alt_ok);
    let now = now_ms();
    let mut i = svc.inner.lock().unwrap();
    // the job goes on (history, sign-in wait, retries) on the exchange the track is on
    if let Some(j) = i.queue.jobs.iter_mut().find(|j| j.id == id) {
        j.site = host.clone();
    }
    if out == Outcome::SignIn {
        i.signin.insert(host.clone());
    } else if signed_in && i.signin.remove(&host) {
        i.queue.wake_signin(Some(&host), now);
    }
    // The first time a replay has to wait, the game says so (before, nothing showed until it went up or failed for good).
    if let Some(j) = i.queue.jobs.iter().find(|j| j.id == id) {
        if let Some((title, text)) = wait_note(j, first_try, &out) {
            crate::clientbridge::notify_upload_waits(&j.game, title, &text);
        }
    }
    // The mod's overlay hears the first final answer (or that a sign-in is needed).
    let mut tell = None;
    let idx = i.queue.jobs.iter().position(|j| j.id == id);
    let mod_ref = idx.map(|x| i.queue.jobs[x].mod_ref.clone());
    let sha = idx.map(|x| i.queue.jobs[x].sha.clone()).unwrap_or_default();
    let key = idx.and_then(|x| run_key(&i.queue.jobs[x].bytes));
    let weak = idx.is_some_and(|x| weak_copy(&i.queue.jobs[x].bytes));
    let done = i.queue.apply(id, out.clone(), now);
    if let Some(ModRef::Bridge { port, id: mid, told: false }) = mod_ref {
        let msg = match (&out, &done) {
            (Outcome::SignIn, _) => Some((false, format!("Sign in to {host} in TM Horizon - the replay waits there."))),
            (_, Some(h)) => Some((h.result == "ok", if h.result == "ok" { "Replay uploaded to TMX by TM Horizon.".to_string() } else { h.detail.clone() })),
            _ => None,
        };
        if let Some((ok, d)) = msg {
            tell = Some((port, mid.clone(), ok, d));
            // The mod drops the job on /v1/result (and may reuse the id after a restart).
            i.pulled.remove(&mid);
            if let Some(j) = i.queue.jobs.iter_mut().find(|j| j.id == id) {
                j.mod_ref = ModRef::Bridge { port, id: mid, told: true };
            }
        }
    }
    if let Some(h) = done {
        crate::clientbridge::notify_upload(&h);
        i.cfg.mark_done(&sha);
        // A not-validable copy TMX refused leaves the run open: a full copy of it may still come and go out.
        if let Some(k) = key.filter(|_| h.result == "ok" || !weak) {
            i.cfg.mark_done(&k);
        }
        i.cfg.add_history(h);
    }
    svc.save(&i);
    (true, tell)
}

/// Handles one job the mod offered. Returns a result to post at once (skips), if any.
pub fn take_mod_job(svc: &Service, port: u16, job: ModJob, bytes: Result<Vec<u8>, String>) -> Option<Tell> {
    let now = now_ms();
    // The exchange lookup for runs on the player's own map happens before the state lock is taken.
    let unlisted = match (site_host(&job.site), bytes.as_ref()) {
        (Some(h), Ok(b)) if job.verified => unlisted_own_run(h, b, &live_lookup),
        _ => false,
    };
    let mut i = svc.inner.lock().unwrap();
    if i.pulled.contains(&job.id) {
        return None;
    }
    let host = site_host(&job.site);
    let game = host.and_then(game_of_site);
    let skip = |i: &mut Inner, why: String| {
        i.cfg.add_history(HistoryEntry {
            at: now,
            game: game.unwrap_or("").into(),
            site: host.map(String::from).unwrap_or_else(|| job.site.clone()),
            map: job.map_name.clone(),
            time_ms: Some(job.time_ms).filter(|t| *t > 0),
            source: "mod".into(),
            result: "skipped".into(),
            detail: why.clone(),
            link: None,
        });
        svc.save(i);
        Some((port, job.id.clone(), false, why))
    };
    let (Some(host), Some(game)) = (host, game) else { return skip(&mut *i, format!("Unknown exchange '{}'", job.site)) };
    if !i.cfg.enabled(game) {
        return skip(&mut *i, format!("Auto-upload to {host} is off in TM Horizon"));
    }
    if !job.verified && !mod_game(game) {
        // Original, Sunrise and ESWC: the module cannot always find the map in the file, but the replay folder and the
        // host log bring the same replay anyway. "Not uploaded" here was wrong (seen 2026-12-23, RaceA3 on TMO).
        return Some((port, job.id.clone(), true, "TM Horizon takes it from the replay folder.".into()));
    }
    if !job.verified {
        return skip(&mut *i, "Not uploaded: the replay could not be matched to this map".into());
    }
    // The file could not be fetched: try again on the next offer.
    let Ok(bytes) = bytes else { return None };
    let name = if job.file_name.is_empty() { "replay.Replay.Gbx".to_string() } else { job.file_name.clone() };
    let time = Some(job.time_ms).filter(|t| *t > 0);
    let from_header = replay_map_name(&bytes).is_some();
    let (name, shown) = upload_names(&name, &bytes, time);
    // The mod's map name only when the header gave none (then `shown` is the file's own name).
    let map = if !from_header && !job.map_name.is_empty() {
        crate::serverquery::strip_format(&job.map_name)
    } else {
        shown
    };
    let j = make_job(game, host, &name, map, time, "mod", bytes, ModRef::Bridge { port, id: job.id.clone(), told: false });
    if unlisted {
        i.cfg.mark_job_done(&j);
        i.cfg.add_history(history_of(&j, "skipped", NOT_ON_TMX, None, now));
        svc.save(&i);
        return Some((port, job.id.clone(), false, NOT_ON_TMX.into()));
    }
    let before = i.cfg.history.len();
    let r = admit(&mut i, j, false, now);
    svc.save(&i);
    match r {
        Ok(Some(_)) => {
            i.pulled.insert(job.id.clone());
            None
        }
        _ => {
            // Already handled or not validable: tell the mod so its queue moves on.
            let why = (i.cfg.history.len() > before).then(|| i.cfg.history[0].detail.clone());
            Some((port, job.id.clone(), false, why.unwrap_or_else(|| "TM Horizon already has this replay".into())))
        }
    }
}

/// The ManiaExchange account page every exchange signs in through (`https://<exchange>/login` leads there).
pub const ACCOUNT_HOST: &str = "account.mania.exchange";

/// Where a silent `https://<host>/login` got to. The exchanges share one ManiaExchange account: while the player is
/// signed in there, that page leads straight back to the exchange, signed in. Some(true): back on `host`.
/// Some(false): the account page asks for name and password, only the player can do that. None: still on the way.
pub fn renew_step(host: &str, url: &str) -> Option<bool> {
    let u = url::Url::parse(url).ok()?;
    let path = u.path().to_ascii_lowercase();
    match u.host_str()? {
        // The page this started from may report late.
        h if h == host && path != "/replayupload" => Some(true),
        ACCOUNT_HOST if path.starts_with("/login") => Some(false),
        _ => None,
    }
}

/// Sign-in check verdict: "ok", "signin" or what went wrong.
pub fn check_verdict(r: &Raw) -> String {
    match (r.stage.as_str(), r.status) {
        ("token", Some(401 | 403)) => "signin".into(),
        ("token", Some(200)) if r.no_token => "signin".into(),
        ("token", Some(200)) => "ok".into(),
        ("token", Some(s)) => format!("TMX answered {s}"),
        _ => r.detail.clone().unwrap_or_else(|| "no answer".into()),
    }
}

/// Enables or disables a game. First enable needs `confirm`.
pub fn set_enabled(svc: &Service, game: &str, enabled: bool, confirm: bool) -> Result<(), String> {
    if !GAMES.contains(&game) {
        return Err("Unknown game".into());
    }
    let mut i = svc.inner.lock().unwrap();
    if enabled && !i.cfg.confirmed {
        if !confirm {
            return Err("confirm".into());
        }
        i.cfg.confirmed = true;
    }
    switch_locked(&mut i, game, enabled, now_ms());
    svc.save(&i);
    Ok(())
}

/// One switch, with the lock held (not saved). Clears `off_by_game`: whoever switches last decides.
fn switch_locked(i: &mut Inner, game: &str, enabled: bool, now: u64) {
    let g = i.cfg.games.entry(game.into()).or_default();
    if enabled && !g.enabled {
        g.since = now;
    }
    g.enabled = enabled;
    g.off_by_game = false;
    if !enabled {
        // Waiting jobs of that game go at once: dropped, not held. Held jobs would go up at the next switch-on,
        // maybe days later and from before that switch-on, which is what "off" must not do. Only an upload that is
        // on its way already finishes (the request is out).
        let gone_now = |j: &Job| j.game == game && j.state != "uploading";
        let gone: Vec<Job> = i.queue.jobs.iter().filter(|j| gone_now(j)).cloned().collect();
        i.queue.jobs.retain(|j| !gone_now(j));
        for j in gone {
            // The mod keeps offering its job until /v1/result: forget that it was taken, so the next offer is
            // answered "off in TM Horizon" and the mod's queue moves on.
            if let ModRef::Bridge { id, told: false, .. } = &j.mod_ref {
                i.pulled.remove(id);
            }
            i.cfg.add_history(history_of(&j, "skipped", SWITCHED_OFF, None, now));
        }
    }
}

/// The switches that upload the replays of a running game, by the site code its Horizon Client reports
/// (`tmn`, `tms`, `tmo`, `tmnf`, `tmuf`). TMUF names TMNF too: both share the replay folder and a Stadium run goes to
/// tmnf.exchange while the TMNF switch is on, so "TMUF off" alone would still upload TMUF's Stadium runs. TMNF alone
/// is enough for TMNF: with TMNF switched off no Stadium replay goes anywhere.
pub fn games_of_game_site(site: &str) -> &'static [&'static str] {
    match site {
        "tmnf" => &["tmnf"],
        "tmuf" => &["tmuf", "tmnf"],
        "tmn" => &["tmn-eswc"],
        "tms" => &["tm-sunrise"],
        "tmo" => &["tm-original"],
        _ => &[],
    }
}

/// What a switch from the game did.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GameSwitch {
    /// Launcher games whose switch moved.
    pub changed: Vec<String>,
    /// TM Horizon uploads this game's replays now (one of its switches is on).
    pub uploading: bool,
}

/// The game's TMX Upload module was switched off (`on` false) or on again (`on` true), reported over the client
/// bridge. Off: every switch of that game that is on goes off, like the player's own switch-off (waiting jobs
/// dropped), and remembers that the game did it. On: only switches the game itself turned off come back, and only
/// after the first-enable question was answered once; a switch the player turned off in TM Horizon stays off (the
/// module then says "Turn it on in TM Horizon"). Nothing else can change here.
pub fn switch_from_game(svc: &Service, site: &str, on: bool) -> Result<GameSwitch, String> {
    let games = games_of_game_site(site);
    if games.is_empty() {
        return Err("unknown game".into());
    }
    let now = now_ms();
    let mut i = svc.inner.lock().unwrap();
    let mut changed = Vec::new();
    for g in games {
        let cur = i.cfg.games.get(*g).cloned().unwrap_or_default();
        if !on && cur.enabled {
            switch_locked(&mut i, g, false, now);
            if let Some(c) = i.cfg.games.get_mut(*g) {
                c.off_by_game = true;
            }
            changed.push(g.to_string());
        } else if on && !cur.enabled && cur.off_by_game && i.cfg.confirmed {
            switch_locked(&mut i, g, true, now);
            changed.push(g.to_string());
        }
    }
    if !changed.is_empty() {
        svc.save(&i);
    }
    let uploading = games.iter().any(|g| i.cfg.enabled(g));
    Ok(GameSwitch { changed, uploading })
}

// ------------------------------------------------------------------ Tauri glue

pub mod app {
    use super::*;
    use crate::state::AppState;
    use tauri::webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder};
    use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, State, Url, WebviewUrl};

    pub const LABEL: &str = "tmxupload";

    enum WvMsg {
        Loaded(String),
        Result(String, String),
        /// The browser process behind the view ended (webguard.rs).
        Gone,
    }

    static CHANNEL: Mutex<Option<std::sync::mpsc::Sender<WvMsg>>> = Mutex::new(None);
    static RUN_LOCK: Mutex<()> = Mutex::new(());
    /// The hidden view is dead or stuck: close it and make a new one before the next page.
    static VIEW_GONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    /// When the account page last asked for a password: not tried again for a while (a sign-in clears it).
    static ACCOUNT_OUT: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    const ACCOUNT_RETRY: Duration = Duration::from_secs(600);

    fn deliver(m: WvMsg) {
        if let Some(tx) = CHANNEL.lock().unwrap().as_ref() {
            let _ = tx.send(m);
        }
    }

    /// Uploads through a hidden webview on the embedded browser's profile.
    pub struct WebUploader<R: Runtime> {
        pub app: AppHandle<R>,
        /// The page of this job was already handed the replay (a crash after that is not repeated at once).
        sent: std::sync::atomic::AtomicBool,
    }

    impl<R: Runtime> WebUploader<R> {
        pub fn new(app: AppHandle<R>) -> Self {
            WebUploader { app, sent: Default::default() }
        }

        fn view(&self, url: Url) -> Result<tauri::Webview<R>, String> {
            if let Some(w) = self.app.get_webview(LABEL) {
                if !VIEW_GONE.load(std::sync::atomic::Ordering::SeqCst) {
                    w.navigate(url).map_err(|e| e.to_string())?;
                    return Ok(w);
                }
                let _ = w.close();
            }
            VIEW_GONE.store(false, std::sync::atomic::Ordering::SeqCst);
            let window = self.app.get_window("main").ok_or("no main window")?;
            let b = WebviewBuilder::new(LABEL, WebviewUrl::External(url)).data_directory(crate::web::profile_dir(&self.app));
            // Same WebView2 environment options as the embedded browser (one profile, one environment).
            #[cfg(windows)]
            let b = b.browser_extensions_enabled(true);
            let b = b
                .on_navigation(|u| {
                    if u.scheme() == "tmhub-upload" {
                        let nonce = u.path().to_string();
                        let data = u.fragment().map(|f| url::form_urlencoded::parse(format!("x={f}").as_bytes()).find(|(k, _)| k == "x").map(|(_, v)| v.into_owned()).unwrap_or_default()).unwrap_or_default();
                        deliver(WvMsg::Result(nonce, data));
                        return false;
                    }
                    u.scheme() == "about" || (u.scheme() == "https" && u.host_str().is_some_and(|h| site_host(h).is_some() || h == ACCOUNT_HOST))
                })
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .on_download(|_, _| false)
                .on_page_load(|_w, p| {
                    if matches!(p.event(), PageLoadEvent::Finished) {
                        deliver(WvMsg::Loaded(p.url().to_string()));
                    }
                });
            let w = window.add_child(b, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0)).map_err(|e| e.to_string())?;
            let _ = w.hide();
            crate::webguard::watch(&w, || {
                VIEW_GONE.store(true, std::sync::atomic::Ordering::SeqCst);
                deliver(WvMsg::Gone);
            });
            Ok(w)
        }

        fn run(&self, host: &str, file_name: &str, bytes: Option<&[u8]>) -> Result<Raw, String> {
            if site_host(host) != Some(host) {
                return Err("not an exchange".into());
            }
            // One page job at a time across every uploader (one hidden view, one channel).
            let _g = RUN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let (tx, rx) = std::sync::mpsc::channel();
            *CHANNEL.lock().unwrap() = Some(tx);
            self.sent.store(false, std::sync::atomic::Ordering::SeqCst);
            let mut first = self.ask(&rx, host, file_name, bytes);
            // Crashed before anything was sent: a new view, once. Later failures wait for the queue's next try.
            if first.is_err() && VIEW_GONE.load(std::sync::atomic::Ordering::SeqCst) && !self.sent.load(std::sync::atomic::Ordering::SeqCst) {
                first = self.ask(&rx, host, file_name, bytes);
            }
            let r = first.and_then(|raw| {
                // Signed out of this exchange only (seen about a week after the sign-in): the shared account signs in again.
                if raw.stage == "token" && classify(host, &raw) == Outcome::SignIn && self.renew(&rx, host) {
                    return self.ask(&rx, host, file_name, bytes);
                }
                Ok(raw)
            });
            *CHANNEL.lock().unwrap() = None;
            if r.is_err() {
                // "did not load" too: whatever is wrong with this view, the next try gets a new one.
                VIEW_GONE.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            if let Some(w) = self.app.get_webview(LABEL) {
                let _ = w.navigate(Url::parse("about:blank").unwrap());
            }
            r
        }

        /// Opens the exchange's login page in the hidden view. True: the ManiaExchange account was still signed in
        /// and the exchange took it. Nothing is typed or read here; a page that wants a password ends it.
        fn renew(&self, rx: &std::sync::mpsc::Receiver<WvMsg>, host: &str) -> bool {
            if ACCOUNT_OUT.lock().unwrap().is_some_and(|t| t.elapsed() < ACCOUNT_RETRY) {
                return false;
            }
            let Ok(url) = Url::parse(&format!("https://{host}/login")) else { return false };
            if self.view(url).is_err() {
                return false;
            }
            let deadline = std::time::Instant::now() + Duration::from_secs(30);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                match rx.recv_timeout(left) {
                    Ok(WvMsg::Loaded(u)) => match renew_step(host, &u) {
                        Some(true) => return true,
                        Some(false) => {
                            *ACCOUNT_OUT.lock().unwrap() = Some(std::time::Instant::now());
                            return false;
                        }
                        None => continue,
                    },
                    Ok(WvMsg::Gone) => return false,
                    Ok(_) => continue,
                    Err(_) => return false,
                }
            }
        }

        /// Opens the upload page and runs the script there once.
        fn ask(&self, rx: &std::sync::mpsc::Receiver<WvMsg>, host: &str, file_name: &str, bytes: Option<&[u8]>) -> Result<Raw, String> {
            use base64::Engine;
            let url = Url::parse(&format!("https://{host}/replayupload")).map_err(|e| e.to_string())?;
            let w = self.view(url)?;
            let deadline = std::time::Instant::now() + Duration::from_secs(45);
            // Wait for the page of that host (its origin is what the fetches need).
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                match rx.recv_timeout(left) {
                    Ok(WvMsg::Loaded(u)) if Url::parse(&u).is_ok_and(|u| u.host_str() == Some(host) && u.path().eq_ignore_ascii_case("/replayupload")) => break,
                    Ok(WvMsg::Gone) => return Err(crate::webguard::reason()),
                    Ok(_) => continue,
                    Err(_) => return Err(format!("{host} did not load")),
                }
            }
            let nonce = format!("{:x}{:x}", now_ms(), std::process::id() as u64 ^ (bytes.map(|b| b.len()).unwrap_or(7) as u64));
            let b64 = bytes.map(|b| base64::engine::general_purpose::STANDARD.encode(b));
            self.sent.store(bytes.is_some(), std::sync::atomic::Ordering::SeqCst);
            w.eval(upload_script(&nonce, file_name, b64.as_deref())).map_err(|e| e.to_string())?;
            let deadline = std::time::Instant::now() + Duration::from_secs(120);
            loop {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                match rx.recv_timeout(left) {
                    Ok(WvMsg::Result(n, data)) if n == nonce => break serde_json::from_str::<Raw>(&data).map_err(|e| format!("bad answer: {e}")),
                    Ok(WvMsg::Gone) => break Err(crate::webguard::reason()),
                    Ok(_) => continue,
                    Err(_) => break Err("the upload did not answer in time".into()),
                }
            }
        }
    }

    impl<R: Runtime> Uploader for WebUploader<R> {
        fn upload(&self, host: &str, file_name: &str, bytes: &[u8]) -> Result<Raw, String> {
            self.run(host, file_name, Some(bytes))
        }
        fn check(&self, host: &str) -> Result<Raw, String> {
            self.run(host, "", None)
        }
    }

    pub fn emit<R: Runtime>(app: &AppHandle<R>) {
        let st = app.state::<Service>().status();
        let _ = app.emit_to("main", "tmx-upload", st);
    }

    /// Starts/stops the handover endpoint with the switches; refreshes the legacy folders.
    fn sync<R: Runtime>(app: &AppHandle<R>) {
        let svc = app.state::<Service>();
        let folders: BTreeMap<String, Vec<PathBuf>> = {
            let st = app.state::<AppState>();
            let instances = crate::instances::list(&st.data_dir);
            let mut m: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
            for g in GAMES.iter().filter(|g| !mod_game(g)) {
                let other = crate::horizoncmds::installs_of(&st, g).into_iter().map(|i| PathBuf::from(i.path));
                let own = instances.iter().filter(|i| i.game == *g).map(|i| PathBuf::from(&i.path));
                let l = copies_of(st.install_dir(g).into_iter().chain(other).chain(own));
                if !l.is_empty() {
                    m.insert(g.to_string(), l);
                }
            }
            // TMNF / TMUF: the shared replay folder in Documents (shown in the settings).
            if let Some(docs) = crate::platform::documents_dir() {
                for g in ["tmnf", "tmuf"] {
                    m.insert(g.into(), vec![crate::tmxfolder::forever_dirs(&docs).remove(1)]);
                }
            }
            m
        };
        let mut i = svc.inner.lock().unwrap();
        i.folders = folders;
        let on = i.cfg.any_enabled();
        // The endpoint stays up while TM Horizon runs, also with every switch off ("uploading": false, no sites):
        // the in-game TMX Upload module reads it to show that upload is off for its game. The extension treats
        // "uploading": false like no answer (it takes the mod's replays itself).
        let no_ports = std::env::var_os("TMHUB_NO_BRIDGE").is_some_and(|v| !v.is_empty() && v != "0"); // screenshot/test builds
        if i.handover.is_none() && !no_ports {
            let a = app.clone();
            let body: Arc<dyn Fn() -> String + Send + Sync> = Arc::new(move || {
                let svc = a.state::<Service>();
                let i = svc.inner.lock().unwrap();
                handover_of(&i.cfg)
            });
            i.handover = Handover::start(&HANDOVER_PORTS, body).ok();
        }
        if !on {
            i.bridge_state = "off".into();
        }
    }

    /// Background threads: uploader, mod bridge, folder/host-log watcher.
    pub fn start<R: Runtime>(app: &AppHandle<R>) {
        sync(app);
        let a = app.clone();
        std::thread::spawn(move || {
            let up = WebUploader::new(a.clone());
            loop {
                let svc = a.state::<Service>();
                let (did, tell) = step(&svc, &up);
                if did {
                    emit(&a);
                }
                if let Some((port, id, ok, detail)) = tell {
                    let key = svc.inner.lock().unwrap().cfg.mod_key.clone();
                    let _ = ModClient::default().result(port, &key, &id, ok, &detail);
                }
                std::thread::sleep(Duration::from_millis(if did { 200 } else { 700 }));
            }
        });
        let a = app.clone();
        std::thread::spawn(move || mod_loop(a));
        let a = app.clone();
        std::thread::spawn(move || loop {
            // The scan may finish after the start: refresh the folders now and then.
            sync(&a);
            watch_once(&a);
            std::thread::sleep(Duration::from_secs(3));
        });
    }

    fn set_bridge<R: Runtime>(app: &AppHandle<R>, state: &str, m: Option<String>) {
        let svc = app.state::<Service>();
        let changed = {
            let mut i = svc.inner.lock().unwrap();
            let c = i.bridge_state != state || (m.is_some() && i.bridge_mod != m);
            i.bridge_state = state.into();
            if m.is_some() {
                i.bridge_mod = m;
            }
            c
        };
        if changed {
            emit(app);
        }
    }

    fn mod_loop<R: Runtime>(app: AppHandle<R>) {
        let client = ModClient::default();
        loop {
            let svc = app.state::<Service>();
            let (on, key) = {
                let i = svc.inner.lock().unwrap();
                (i.cfg.any_enabled(), i.cfg.mod_key.clone())
            };
            if !on {
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            let Some((port, ver)) = client.find() else {
                set_bridge(&app, "no-game", None);
                std::thread::sleep(Duration::from_secs(5));
                continue;
            };
            if key.is_empty() {
                set_bridge(&app, "pairing", ver);
                if let Ok(Some(k)) = client.pair(port) {
                    let mut i = svc.inner.lock().unwrap();
                    i.cfg.mod_key = k;
                    svc.save(&i);
                }
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            match client.next(port, &key, MOD_WAIT_S) {
                Ok(Next::Unauthorized) => {
                    let mut i = svc.inner.lock().unwrap();
                    i.cfg.mod_key.clear();
                    svc.save(&i);
                }
                Ok(Next::Empty) => set_bridge(&app, "connected", ver),
                Ok(Next::Job(job)) => {
                    set_bridge(&app, "connected", ver);
                    let known = svc.inner.lock().unwrap().pulled.contains(&job.id);
                    if known {
                        // Still in the mod's queue until /v1/result: don't spin on it.
                        std::thread::sleep(Duration::from_secs(2));
                        continue;
                    }
                    let bytes = client.file(port, &key, &job.id);
                    if let Some((p, id, ok, d)) = take_mod_job(&svc, port, job, bytes) {
                        let _ = client.result(p, &key, &id, ok, &d);
                    }
                    emit(&app);
                }
                Err(_) => {
                    set_bridge(&app, "no-game", None);
                    std::thread::sleep(Duration::from_secs(3));
                }
            }
        }
    }

    fn watch_once<R: Runtime>(app: &AppHandle<R>) {
        let svc = app.state::<Service>();
        // TMNF / TMUF: the Documents replay folder (works with or without the 100% TMX mod).
        let forever = {
            let i = svc.inner.lock().unwrap();
            i.cfg.enabled("tmnf") || i.cfg.enabled("tmuf")
        };
        let mut any = false;
        if forever {
            if let Some(docs) = crate::platform::documents_dir() {
                any |= svc.scan_forever(&docs, now_ms()) > 0;
            }
        }
        any |= svc.scan_legacy(now_ms()) > 0;
        if any {
            emit(app);
        }
    }

    // -------------------------------------------------------------- commands

    #[tauri::command(async)]
    pub fn tmx_upload_status(svc: State<Service>) -> Status {
        svc.status()
    }

    #[tauri::command(async)]
    pub fn tmx_upload_set<R: Runtime>(app: AppHandle<R>, svc: State<Service>, game: String, enabled: bool, confirm: Option<bool>) -> Result<Status, String> {
        set_enabled(&svc, &game, enabled, confirm.unwrap_or(false))?;
        sync(&app);
        emit(&app);
        Ok(svc.status())
    }

    /// The game's TMX Upload module was switched off or on (client bridge, `POST /v1/upload/switch`).
    pub fn game_switch<R: Runtime>(app: &AppHandle<R>, site: &str, on: bool) -> Result<GameSwitch, String> {
        let r = switch_from_game(&app.state::<Service>(), site, on)?;
        if !r.changed.is_empty() {
            sync(app);
            emit(app);
        }
        Ok(r)
    }

    #[tauri::command(async)]
    pub fn tmx_upload_file<R: Runtime>(app: AppHandle<R>, svc: State<Service>, game: String, path: String) -> Result<Status, String> {
        let p = PathBuf::from(&path);
        if crate::maps::gbx_kind(&path) != Some(crate::maps::GbxKind::Replay) {
            return Err("Not a .Replay.Gbx file".into());
        }
        // A file from a known install goes to that game's exchange, whatever the picker showed.
        let game = {
            let i = svc.inner.lock().unwrap();
            game_for_path(&i.folders, &p).unwrap_or(game)
        };
        svc.enqueue_file(&game, &p, "manual", None)?;
        emit(&app);
        Ok(svc.status())
    }

    #[tauri::command(async)]
    pub fn tmx_upload_clear<R: Runtime>(app: AppHandle<R>, svc: State<Service>) -> Status {
        {
            let mut i = svc.inner.lock().unwrap();
            i.cfg.history.clear();
            svc.save(&i);
        }
        emit(&app);
        svc.status()
    }

    /// File picker for "Upload replay…" (replays only).
    #[tauri::command]
    pub async fn tmx_upload_pick<R: Runtime>(app: AppHandle<R>) -> Result<Option<String>, String> {
        use tauri_plugin_dialog::DialogExt;
        let picked = tauri::async_runtime::spawn_blocking(move || app.dialog().file().set_title("Replay file").add_filter("TrackMania replays", &["Replay.Gbx", "Gbx", "gbx"]).blocking_pick_file())
            .await
            .map_err(|e| e.to_string())?;
        Ok(picked.and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned()))
    }

    /// The player opened `page` in the embedded browser, and the sign-in to `hosts` changed: replays that wait
    /// for one of them are tried now. The page itself counts too (at most every 30 s), because signing in again
    /// after an expired session does not always change which cookies there are.
    pub fn sign_in_changed<R: Runtime>(app: &AppHandle<R>, hosts: &[&str], page: &str) {
        let svc = app.state::<Service>();
        let woke = {
            let mut i = svc.inner.lock().unwrap();
            let mut any = false;
            let now = now_ms();
            let exchange = |h: &str| site_host(h) == Some(h);
            if hosts.iter().any(|h| exchange(h)) {
                // One account for all exchanges: after a sign-in to one the others can sign in by themselves (renew).
                *ACCOUNT_OUT.lock().unwrap() = None;
                any = i.queue.jobs.iter().any(|j| j.state == "signin");
                i.queue.wake_signin(None, now);
            } else if exchange(page) && now >= i.queue.last_upload_ms + 30_000 && i.queue.jobs.iter().any(|j| j.state == "signin" && j.site == page) {
                *ACCOUNT_OUT.lock().unwrap() = None;
                any = true;
                i.queue.wake_signin(Some(page), now);
            }
            any
        };
        if woke {
            emit(app);
        }
    }

    /// Retries jobs that wait for a sign-in (after the user signed in).
    #[tauri::command(async)]
    pub fn tmx_upload_retry<R: Runtime>(app: AppHandle<R>, svc: State<Service>) -> Status {
        {
            let mut i = svc.inner.lock().unwrap();
            i.queue.wake_signin(None, now_ms());
            for j in i.queue.jobs.iter_mut().filter(|j| j.state == "retry") {
                j.due_ms = 0;
            }
        }
        emit(&app);
        svc.status()
    }

    /// Sign-in check of one exchange (one page load, no upload): "ok" | "signin" | error text.
    #[tauri::command]
    pub async fn tmx_upload_check<R: Runtime>(app: AppHandle<R>, site: String) -> Result<String, String> {
        let host = site_host(&site).ok_or("Unknown exchange")?;
        let a = app.clone();
        let r = tauri::async_runtime::spawn_blocking(move || WebUploader::new(a).check(host)).await.map_err(|e| e.to_string())??;
        let svc = app.state::<Service>();
        let verdict = check_verdict(&r);
        {
            let mut i = svc.inner.lock().unwrap();
            if verdict == "signin" {
                i.signin.insert(host.into());
            } else if verdict == "ok" {
                i.signin.remove(host);
                i.queue.wake_signin(Some(host), now_ms());
            }
        }
        emit(&app);
        Ok(verdict)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    // ------------------------------------------------------------ helpers: fake servers

    /// A tiny HTTP server for tests: `handler(method, path_and_query, headers, body) -> (status, body)`.
    fn serve(handler: Arc<dyn Fn(&str, &str, &str, &[u8]) -> (u16, Vec<u8>) + Send + Sync>) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let h = handler.clone();
                std::thread::spawn(move || {
                    let mut c = c;
                    let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
                    let mut buf = vec![];
                    let mut chunk = [0u8; 8192];
                    let head_end = loop {
                        match c.read(&mut chunk) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => buf.extend_from_slice(&chunk[..n]),
                        }
                        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            break p;
                        }
                    };
                    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
                    let len = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                    let mut body = buf[head_end + 4..].to_vec();
                    while body.len() < len {
                        match c.read(&mut chunk) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => body.extend_from_slice(&chunk[..n]),
                        }
                    }
                    let first = head.lines().next().unwrap_or("").to_string();
                    let mut p = first.split(' ');
                    let (m, t) = (p.next().unwrap_or("").to_string(), p.next().unwrap_or("").to_string());
                    let (status, out) = h(&m, &t, &head, &body);
                    let resp = format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len());
                    let _ = c.write_all(resp.as_bytes());
                    let _ = c.write_all(&out);
                });
            }
        });
        port
    }

    /// Fake exchange: signed in when the request carries `Cookie: session=ok`. Like TMX, the
    /// upload page answers 401 when signed out but still carries a token.
    struct FakeExchange {
        port: u16,
        uploads: Arc<AtomicUsize>,
    }

    fn fake_exchange(fail_first: usize) -> FakeExchange {
        let uploads = Arc::new(AtomicUsize::new(0));
        let u2 = uploads.clone();
        let port = serve(Arc::new(move |m: &str, t: &str, head: &str, body: &[u8]| {
            let signed = head.to_ascii_lowercase().contains("cookie: session=ok");
            match (m, t) {
                ("GET", "/replayupload") => (if signed { 200 } else { 401 }, br#"<body data-antiforgery="tok123">"#.to_vec()),
                ("POST", "/api/replays/upload") => {
                    let n = u2.fetch_add(1, Ordering::SeqCst);
                    let text = String::from_utf8_lossy(body);
                    if !signed {
                        return (401, b"{}".to_vec());
                    }
                    if !text.contains("tok123") || !text.contains("name=\"file\"") {
                        return (400, br#"{"detail":"bad form"}"#.to_vec());
                    }
                    if n < fail_first {
                        return (503, b"busy".to_vec());
                    }
                    if text.contains("NOTVALID") {
                        return (400, br#"{"detail":"This replay is not validable."}"#.to_vec());
                    }
                    if text.contains("SLOWRUN") {
                        return (400, br#"{"detail":"Your replay is not faster than your current record."}"#.to_vec());
                    }
                    (200, br#"{"Track":{"TrackId":4242,"TrackName":"A01-Race"}}"#.to_vec())
                }
                _ => (404, b"{}".to_vec()),
            }
        }));
        FakeExchange { port, uploads }
    }

    /// Test uploader: the same two requests as the webview script, over plain HTTP to the fake
    /// exchange, with or without the session cookie. Never talks to a real exchange.
    struct HttpUploader {
        port: u16,
        signed_in: AtomicBool,
    }

    impl HttpUploader {
        fn get(&self) -> Result<(u16, String), String> {
            let mut r = ureq::get(&format!("http://127.0.0.1:{}/replayupload", self.port));
            if self.signed_in.load(Ordering::SeqCst) {
                r = r.set("Cookie", "session=ok");
            }
            match r.call() {
                Ok(x) => Ok((x.status(), x.into_string().unwrap_or_default())),
                Err(ureq::Error::Status(s, x)) => Ok((s, x.into_string().unwrap_or_default())),
                Err(e) => Err(e.to_string()),
            }
        }
    }

    impl Uploader for HttpUploader {
        fn check(&self, _host: &str) -> Result<Raw, String> {
            let (s, html) = self.get()?;
            Ok(Raw { stage: "token".into(), status: Some(s), no_token: !html.contains("data-antiforgery"), ..Default::default() })
        }
        fn upload(&self, _host: &str, name: &str, bytes: &[u8]) -> Result<Raw, String> {
            let (s, html) = self.get()?;
            let tok = html.split("data-antiforgery=\"").nth(1).and_then(|r| r.split('"').next()).map(String::from);
            if s != 200 || tok.is_none() {
                return Ok(Raw { stage: "token".into(), status: Some(s), no_token: tok.is_none(), ..Default::default() });
            }
            let b = "----tmhubtest";
            let mut body = format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
            body.extend_from_slice(bytes);
            body.extend_from_slice(format!("\r\n--{b}\r\nContent-Disposition: form-data; name=\"__RequestVerificationToken\"\r\n\r\n{}\r\n--{b}--\r\n", tok.unwrap()).as_bytes());
            let mut r = ureq::post(&format!("http://127.0.0.1:{}/api/replays/upload", self.port)).set("Content-Type", &format!("multipart/form-data; boundary={b}"));
            if self.signed_in.load(Ordering::SeqCst) {
                r = r.set("Cookie", "session=ok");
            }
            let (status, text) = match r.send_bytes(&body) {
                Ok(x) => (x.status(), x.into_string().unwrap_or_default()),
                Err(ureq::Error::Status(s, x)) => (s, x.into_string().unwrap_or_default()),
                Err(e) => return Err(e.to_string()),
            };
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
            let t = v.get("Track");
            Ok(Raw {
                stage: "upload".into(),
                status: Some(status),
                ok: t.is_some(),
                track_id: t.and_then(|t| t.get("TrackId")).and_then(|x| x.as_i64()),
                track_name: t.and_then(|t| t.get("TrackName")).and_then(|x| x.as_str()).map(String::from),
                detail: v.get("detail").and_then(|x| x.as_str()).map(String::from),
                ..Default::default()
            })
        }
    }

    fn replay_bytes(tag: &str, validable: bool) -> Vec<u8> {
        let mut b = b"GBX\x06\x00BUCR".to_vec();
        b.extend_from_slice(format!("<header type=\"replay\" exever=\"2.11.26\"><challenge uid=\"UID123\"/><times best=\"25120\" respawns=\"0\" stuntscore=\"0\" validable=\"{}\"/></header>", if validable { 1 } else { 0 }).as_bytes());
        b.extend_from_slice(tag.as_bytes());
        b
    }

    #[test]
    fn upload_name_is_the_map_and_time_not_the_autosave_file() {
        // A tester's upload 2026-12-01: the autosave "Kiemmas_$nPS-Short-Desert 2" went up under that name.
        let mut b = b"GBX\x06\x00BUCR".to_vec();
        b.extend_from_slice(b"<header type=\"replay\" exever=\"2.11.26\"><challenge uid=\"U\" name=\"$nPS-Short-Desert 2\" author=\"a\"/><times best=\"74760\" respawns=\"0\" validable=\"1\"/></header>");
        let (file, shown) = upload_names("Kiemmas_$nPS-Short-Desert 2.Replay.Gbx", &b, None);
        assert_eq!(shown, "PS-Short-Desert 2(01'14''76)");
        assert_eq!(file, "PS-Short-Desert 2(01'14''76).Replay.Gbx");
        // The time the mod reports wins over the header's.
        assert_eq!(upload_names("x.Replay.Gbx", &b, Some(25120)).1, "PS-Short-Desert 2(00'25''12)");
        // No map name in the header: the file keeps its name, shown without format codes.
        let (file, shown) = upload_names("Kiemmas_$nA01.Replay.Gbx", &replay_bytes("t", true), None);
        assert_eq!((file.as_str(), shown.as_str()), ("Kiemmas_$nA01.Replay.Gbx", "Kiemmas_A01"));
    }

    fn svc() -> (tempfile::TempDir, Service) {
        let t = tempfile::tempdir().unwrap();
        let s = Service::new(t.path());
        (t, s)
    }

    fn run_until_idle(s: &Service, up: &dyn Uploader) -> Vec<Tell> {
        let mut tells = vec![];
        for _ in 0..20 {
            let (did, tell) = step(s, up);
            tells.extend(tell);
            if !did {
                break;
            }
            s.inner.lock().unwrap().queue.last_upload_ms = 0; // tests skip the 2 s gap
        }
        tells
    }

    // ------------------------------------------------------------ tests

    #[test]
    fn sites_and_games() {
        assert_eq!(site_host("tmn"), Some("nations.tm-exchange.com"));
        assert_eq!(site_host("TMNF"), Some("tmnf.exchange"));
        assert_eq!(site_host("tms"), Some("sunrise.tm-exchange.com"));
        assert_eq!(site_host("evil.example"), None);
        assert_eq!(game_of_site("original.tm-exchange.com"), Some("tm-original"));
        assert_eq!(site_of_game("tm2020"), None, "only the classic exchanges");
        assert!(mod_game("tmuf") && !mod_game("tmn-eswc"));
    }

    /// Answers per exchange host, and the hosts asked in order.
    struct SiteUploader {
        has_track: Vec<&'static str>,
        asked: Mutex<Vec<String>>,
    }
    impl Uploader for SiteUploader {
        fn check(&self, _host: &str) -> Result<Raw, String> {
            Ok(Raw { stage: "token".into(), status: Some(200), ..Default::default() })
        }
        fn upload(&self, host: &str, _name: &str, bytes: &[u8]) -> Result<Raw, String> {
            self.asked.lock().unwrap().push(host.to_string());
            if String::from_utf8_lossy(bytes).contains("NADEO") {
                return Ok(Raw { stage: "upload".into(), status: Some(400), detail: Some("Replays on Nadeo, Star and Classic tracks are required to be driven online with Competition Patch 2.0.".into()), ..Default::default() });
            }
            if self.has_track.contains(&host) {
                return Ok(Raw { stage: "upload".into(), status: Some(200), ok: true, track_id: Some(5958), track_name: Some("001_La_Terre".into()), ..Default::default() });
            }
            Ok(Raw { stage: "upload".into(), status: Some(400), detail: Some("Could not find a track to upload this replay to.".into()), ..Default::default() })
        }
    }

    #[test]
    fn forever_upload_goes_to_the_exchange_of_the_track() {
        // TMUF via TMLoader reports "tmnf": a TMUF-X track is found on the second try
        let up = SiteUploader { has_track: vec!["tmuf.exchange"], asked: Mutex::new(vec![]) };
        let (host, out, _) = upload_on_track_site(&up, "tmnf.exchange".into(), "r.Replay.Gbx", b"x", true);
        assert_eq!(host, "tmuf.exchange");
        assert_eq!(out, Outcome::Done { link: Some("https://tmuf.exchange/trackshow/5958".into()), track: Some("001_La_Terre".into()) });
        assert_eq!(*up.asked.lock().unwrap(), vec!["tmnf.exchange", "tmuf.exchange"]);
        // the other way round too (a Nations track driven in TMUF)
        let up = SiteUploader { has_track: vec!["tmnf.exchange"], asked: Mutex::new(vec![]) };
        assert_eq!(upload_on_track_site(&up, "tmuf.exchange".into(), "r", b"x", true).0, "tmnf.exchange");
        // on neither: the first answer stays, one try each
        let up = SiteUploader { has_track: vec![], asked: Mutex::new(vec![]) };
        let (host, out, _) = upload_on_track_site(&up, "tmnf.exchange".into(), "r", b"x", true);
        assert_eq!(host, "tmnf.exchange");
        assert!(matches!(out, Outcome::Refused(d) if track_not_on_site(&d)));
        assert_eq!(up.asked.lock().unwrap().len(), 2);
        // TMX's Competition Patch rule is final: no second exchange
        let up = SiteUploader { has_track: vec!["tmuf.exchange"], asked: Mutex::new(vec![]) };
        let (_, out, _) = upload_on_track_site(&up, "tmnf.exchange".into(), "r", b"NADEO", true);
        assert!(matches!(out, Outcome::Refused(d) if d.contains("Competition Patch")));
        assert_eq!(up.asked.lock().unwrap().len(), 1);
        // the old exchanges have no partner
        let up = SiteUploader { has_track: vec!["tmuf.exchange"], asked: Mutex::new(vec![]) };
        let (host, _, _) = upload_on_track_site(&up, "original.tm-exchange.com".into(), "r", b"x", true);
        assert_eq!(host, "original.tm-exchange.com");
        assert_eq!(up.asked.lock().unwrap().len(), 1);
    }

    #[test]
    fn replay_header_and_names() {
        let m = replay_meta(&replay_bytes("x", true));
        assert_eq!(m, ReplayMeta { uid: Some("UID123".into()), best_ms: Some(25120), validable: Some(true) });
        assert_eq!(replay_meta(&replay_bytes("x", false)).validable, Some(false));
        assert_eq!(replay_meta(b"not a replay"), ReplayMeta::default());
        assert_eq!(display_name("A01(00'25''12).Replay.Gbx"), "A01(00'25''12)");
        assert_eq!(display_name("x.replay.gbx"), "x");
    }

    #[test]
    fn classify_answers() {
        let raw = |stage: &str, status: u16| Raw { stage: stage.into(), status: Some(status), ..Default::default() };
        assert_eq!(classify("tmnf.exchange", &raw("token", 401)), Outcome::SignIn);
        assert_eq!(classify("tmnf.exchange", &Raw { no_token: true, ..raw("token", 200) }), Outcome::SignIn);
        assert!(matches!(classify("tmnf.exchange", &raw("token", 502)), Outcome::Retry(_)));
        let ok = Raw { ok: true, track_id: Some(7), track_name: Some("A01".into()), ..raw("upload", 200) };
        assert_eq!(classify("tmnf.exchange", &ok), Outcome::Done { link: Some("https://tmnf.exchange/trackshow/7".into()), track: Some("A01".into()) });
        assert_eq!(classify("tmnf.exchange", &Raw { detail: Some("not faster".into()), ..raw("upload", 400) }), Outcome::Refused("not faster".into()));
        assert!(matches!(classify("x", &raw("upload", 429)), Outcome::Retry(_)));
        assert!(matches!(classify("x", &raw("upload", 503)), Outcome::Retry(_)));
        // The upload page answered 200 before this: signed in, TMX refuses the upload itself.
        assert!(matches!(classify("x", &raw("upload", 401)), Outcome::Retry(d) if d.contains("401")));
        assert!(matches!(classify("x", &Raw { stage: "error".into(), detail: Some("Failed to fetch".into()), ..Default::default() }), Outcome::Retry(_)));
    }

    fn job(sha: &str) -> Job {
        let mut j = make_job("tmnf", "tmnf.exchange", "a.Replay.Gbx", "A".into(), None, "manual", sha.as_bytes().to_vec(), ModRef::None);
        j.sha = sha.into();
        j
    }

    #[test]
    fn queue_gap_backoff_and_dedupe() {
        let mut q = Queue::default();
        let a = q.push(job("a"), 1000).unwrap();
        assert!(q.push(job("a"), 1000).is_none(), "same replay twice");
        let b = q.push(job("b"), 1000).unwrap();
        assert_eq!(q.next_due(1000), None, "2 s after the start (last upload at 0)");
        assert_eq!(q.next_due(3000), Some(0));
        q.jobs[0].state = "uploading".into();
        assert_eq!(q.next_due(3000), None, "one at a time");
        // Transient failures back off 5 s, 15 s, ...
        assert!(q.apply(a, Outcome::Retry("503".into()), 5000).is_none());
        assert_eq!(q.jobs[0].due_ms, 10_000);
        assert_eq!(q.next_due(6000), None, "2 s gap after any upload");
        assert_eq!(q.next_due(7000).map(|i| q.jobs[i].id), Some(b));
        for (n, s) in BACKOFF_S.iter().enumerate().skip(1) {
            assert!(q.apply(a, Outcome::Retry("503".into()), 100_000).is_none());
            assert_eq!(q.jobs[0].attempts as usize, n + 1);
            assert_eq!(q.jobs[0].due_ms, 100_000 + s * 1000);
        }
        let h = q.apply(a, Outcome::Retry("503".into()), 200_000).unwrap();
        assert_eq!(h.result, "failed");
        assert!(h.detail.starts_with("Gave up after 8 tries"));
        // Sign-in: waits without using up tries, wakes when signed in.
        assert!(q.apply(b, Outcome::SignIn, 300_000).is_none());
        assert_eq!(q.jobs[0].state, "signin");
        assert_eq!(q.jobs[0].attempts, 0);
        q.wake_signin(None, 301_000);
        assert_eq!(q.next_due(303_000), Some(0));
        let h = q.apply(b, Outcome::Refused("slower".into()), 304_000).unwrap();
        assert_eq!((h.result.as_str(), h.detail.as_str()), ("refused", "slower"));
        assert!(q.jobs.is_empty());
    }

    fn job_on(site: &str, tag: &str) -> Job {
        let mut j = job(tag);
        j.site = site.into();
        j
    }

    #[test]
    fn signed_out_asks_once_per_exchange_and_does_not_hold_up_the_others() {
        // My queue on 2026-12-06: every waiting replay asked TMX every 90 s, 978 page loads in a day.
        let mut q = Queue::default();
        for n in 0..50 {
            q.push(job_on("nations.tm-exchange.com", &format!("n{n}")), 1000);
        }
        let mut now = 10_000u64;
        let mut asked = 0;
        while now < 24 * 3600 * 1000 {
            if let Some(i) = q.next_due(now) {
                asked += 1;
                let id = q.jobs[i].id;
                assert!(q.apply(id, Outcome::SignIn, now).is_none());
            }
            now += 1000;
        }
        assert_eq!(q.jobs.len(), 50, "nothing is dropped");
        assert!(q.jobs.iter().all(|j| j.state == "signin"));
        assert!((90..=100).contains(&asked), "about one look per 15 min for the whole exchange, was {asked}");
        // A new replay for an exchange with a sign-in goes first, also when the others are due as well.
        q.wake_signin(None, now);
        let o = q.push(job_on("original.tm-exchange.com", "o"), now).unwrap();
        assert_eq!(q.next_due(now + 3000).map(|i| q.jobs[i].id), Some(o));
        // Signed in to one exchange: only its replays wake.
        q.apply(o, Outcome::SignIn, now + 3000);
        for j in q.jobs.iter_mut() {
            j.due_ms = u64::MAX;
        }
        q.wake_signin(Some("original.tm-exchange.com"), now + 5000);
        assert_eq!(q.next_due(now + 9000).map(|i| q.jobs[i].id), Some(o));
        assert_eq!(q.jobs.iter().filter(|j| j.due_ms != u64::MAX).count(), 1);
    }

    #[test]
    fn a_silent_sign_in_ends_on_the_exchange_or_at_the_password() {
        // The way seen on 2026-12-23 (original.tm-exchange.com, account signed in).
        let h = "original.tm-exchange.com";
        assert_eq!(renew_step(h, "https://original.tm-exchange.com/replayupload"), None, "late report of the page before");
        assert_eq!(renew_step(h, "https://account.mania.exchange/connect/authorize?client_id=firstparty"), None);
        assert_eq!(renew_step(h, "https://account.mania.exchange/connect/authorize/callback?client_id=firstparty"), None);
        assert_eq!(renew_step(h, "https://original.tm-exchange.com/login?token=x"), Some(true));
        assert_eq!(renew_step(h, "https://account.mania.exchange/login?ReturnUrl=x"), Some(false), "password needed");
        assert_eq!(renew_step(h, "https://tmnf.exchange/"), None);
        assert_eq!(renew_step(h, "about:blank"), None);
    }

    #[test]
    fn the_game_hears_once_that_a_replay_waits() {
        let j = job_on("original.tm-exchange.com", "a");
        let (_, text) = wait_note(&j, true, &Outcome::SignIn).unwrap();
        assert_eq!(text, "Sign in to original.tm-exchange.com in TM Horizon");
        assert_eq!(wait_note(&j, true, &Outcome::Retry("TMX error (500)".into())).unwrap().1, "TMX error (500). Trying again");
        assert_eq!(wait_note(&j, false, &Outcome::SignIn), None, "only after the first try");
        assert_eq!(wait_note(&j, true, &Outcome::Refused("slower".into())), None, "final answers have their own note");
    }

    #[test]
    fn upload_flow_against_fake_exchange() {
        let ex = fake_exchange(1);
        let up = HttpUploader { port: ex.port, signed_in: AtomicBool::new(false) };
        let (_t, s) = svc();
        set_enabled(&s, "tmnf", true, true).unwrap();
        {
            let mut i = s.inner.lock().unwrap();
            admit(&mut i, make_job("tmnf", "tmnf.exchange", "A01.Replay.Gbx", "A01".into(), None, "manual", replay_bytes("FAST", true), ModRef::None), true, 0).unwrap();
        }
        // Signed out: the job waits for a sign-in, the site is listed.
        run_until_idle(&s, &up);
        assert_eq!(s.status().signin, vec!["tmnf.exchange"]);
        assert_eq!(s.status().queue[0].state, "signin");
        assert_eq!(up.check("tmnf.exchange").map(|r| classify("tmnf.exchange", &r)).unwrap(), Outcome::SignIn);
        // Signed in: first try 503 (retry with backoff), then uploaded.
        up.signed_in.store(true, Ordering::SeqCst);
        s.inner.lock().unwrap().queue.wake_signin(None, 0);
        run_until_idle(&s, &up);
        let st = s.status();
        assert_eq!(st.queue[0].state, "retry");
        assert!(st.signin.is_empty());
        s.inner.lock().unwrap().queue.jobs[0].due_ms = 0;
        run_until_idle(&s, &up);
        let st = s.status();
        assert!(st.queue.is_empty());
        assert_eq!(st.history[0].result, "ok");
        assert_eq!(st.history[0].link.as_deref(), Some("https://tmnf.exchange/trackshow/4242"));
        assert_eq!(st.history[0].time_ms, Some(25120));
        // TMX's "not faster than your record" is final.
        {
            let mut i = s.inner.lock().unwrap();
            admit(&mut i, make_job("tmnf", "tmnf.exchange", "A01.Replay.Gbx", "A01".into(), None, "manual", replay_bytes("SLOWRUN", true), ModRef::None), true, 0).unwrap();
        }
        run_until_idle(&s, &up);
        let st = s.status();
        assert_eq!(st.history[0].result, "refused");
        assert!(st.history[0].detail.contains("not faster"));
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 3);
        // The config was saved with the history and the handled replays.
        let c = load_config(&s.cfg_path);
        assert_eq!(c.history.len(), 2);
        assert_eq!(c.done.len(), 3, "two file hashes and the run (map + time) both replays share");
    }

    #[test]
    fn not_validable_goes_to_tmx_and_duplicates_are_skipped() {
        let (_t, s) = svc();
        set_enabled(&s, "tmn-eswc", true, true).unwrap();
        let mut i = s.inner.lock().unwrap();
        // validable="0" is on every Original/Sunrise/ESWC autosave and TMX takes them: queued, not skipped
        let j = make_job("tmn-eswc", "nations.tm-exchange.com", "lan.Replay.Gbx", "lan".into(), None, "folder", replay_bytes("x", false), ModRef::None);
        assert!(admit(&mut i, j.clone(), false, 0).unwrap().is_some());
        assert!(i.cfg.history.is_empty());
        assert!(admit(&mut i, j, false, 0).unwrap().is_none(), "the same file is not queued twice");
        let (_t2, s2) = svc();
        let mut i2 = s2.inner.lock().unwrap();
        let m = make_job("tmn-eswc", "nations.tm-exchange.com", "m.Replay.Gbx", "m".into(), None, "manual", replay_bytes("m", false), ModRef::None);
        assert!(admit(&mut i2, m, true, 0).unwrap().is_some(), "manual too");
        let ok = make_job("tmn-eswc", "nations.tm-exchange.com", "a.Replay.Gbx", "a".into(), None, "folder", replay_bytes("y", true), ModRef::None);
        let (_t3, s3) = svc();
        set_enabled(&s3, "tmn-eswc", true, true).unwrap();
        let mut i3 = s3.inner.lock().unwrap();
        i3.cfg.mark_done(&ok.sha);
        assert_eq!(admit(&mut i3, ok.clone(), false, 0), Ok(None), "already handled");
        assert!(admit(&mut i3, ok, true, 0).unwrap().is_some(), "manual upload may repeat");
    }

    #[test]
    fn a_manual_upload_goes_to_the_game_whose_install_holds_the_file() {
        let mut f = BTreeMap::new();
        f.insert("tm-sunrise".to_string(), vec![PathBuf::from(r"C:\Games\TMSunrise")]);
        f.insert("tm-original".to_string(), vec![PathBuf::from(r"D:\TMO"), PathBuf::from(r"C:\Games\TMO")]);
        let p = PathBuf::from(r"C:\Games\TMSunrise\GameData\Tracks\Replays\My Replays\A(01'03''51).Replay.Gbx");
        assert_eq!(game_for_path(&f, &p).as_deref(), Some("tm-sunrise"));
        assert_eq!(game_for_path(&f, &PathBuf::from(r"c:\games\tmo\GameData\x.Replay.Gbx")).as_deref(), Some("tm-original"));
        assert_eq!(game_for_path(&f, &PathBuf::from(r"C:\Games\TMSunrise2\x.Replay.Gbx")), None, "a sibling folder is not inside");
        assert_eq!(game_for_path(&f, &PathBuf::from(r"C:\Users\me\Documents\TrackMania\Tracks\Replays\x.Replay.Gbx")), None);
    }

    #[test]
    fn a_not_validable_autosave_waits_for_the_full_copy() {
        let mut q = Queue::default();
        let auto = make_job("tm-sunrise", "sunrise.tm-exchange.com", "me_A.Replay.gbx", "A".into(), None, "folder", replay_bytes("NOTVALID", false), ModRef::None);
        let id = q.push(auto, 1_000).unwrap();
        assert_eq!(q.next_due(1_000 + WEAK_HOLD_MS - 1), None, "the autosave waits");
        // the mod's copy turns up a few seconds later: it takes the job's place and goes at once
        let full = make_job("tm-sunrise", "sunrise.tm-exchange.com", "A(00'25''12).Replay.Gbx", "A".into(), None, "host", replay_bytes("full", true), ModRef::None);
        assert_eq!(q.push(full, 4_000), Some(id));
        assert_eq!(q.next_due(4_000), Some(0), "the full copy is not held");
        // no full copy: the autosave goes after the wait
        let mut q2 = Queue::default();
        let auto2 = make_job("tm-sunrise", "sunrise.tm-exchange.com", "me_A.Replay.gbx", "A".into(), None, "folder", replay_bytes("NOTVALID", false), ModRef::None);
        q2.push(auto2, 1_000);
        assert_eq!(q2.next_due(1_000 + WEAK_HOLD_MS), Some(0));
    }

    #[test]
    fn a_full_copy_replaces_and_follows_a_not_validable_autosave() {
        let ex = fake_exchange(0);
        let up = HttpUploader { port: ex.port, signed_in: AtomicBool::new(true) };
        // Both copies of one run in the same scan: the full one replaces the autosave in the queue.
        let (_t, s) = svc();
        set_enabled(&s, "tm-original", true, true).unwrap();
        {
            let mut i = s.inner.lock().unwrap();
            let auto = make_job("tm-original", "original.tm-exchange.com", "me_A.Replay.gbx", "A".into(), None, "folder", replay_bytes("NOTVALID", false), ModRef::None);
            let full = make_job("tm-original", "original.tm-exchange.com", "A(00'25''12).Replay.Gbx", "A".into(), None, "folder", replay_bytes("full", true), ModRef::None);
            let a = admit(&mut i, auto, false, 0).unwrap();
            assert_eq!(admit(&mut i, full, false, 0).unwrap(), a, "same job, now with the full copy");
            assert_eq!(i.queue.jobs.len(), 1);
        }
        run_until_idle(&s, &up);
        assert_eq!(s.status().history[0].result, "ok");
        // The other order, or the full copy turning up later: the refused autosave does not settle the run.
        let (_t2, s2) = svc();
        set_enabled(&s2, "tm-original", true, true).unwrap();
        {
            let mut i = s2.inner.lock().unwrap();
            let auto = make_job("tm-original", "original.tm-exchange.com", "me_A.Replay.gbx", "A".into(), None, "folder", replay_bytes("NOTVALID", false), ModRef::None);
            admit(&mut i, auto, false, 0).unwrap();
        }
        run_until_idle(&s2, &up);
        assert_eq!(s2.status().history[0].result, "refused");
        {
            let mut i = s2.inner.lock().unwrap();
            let full = make_job("tm-original", "original.tm-exchange.com", "A(00'25''12).Replay.Gbx", "A".into(), None, "folder", replay_bytes("full", true), ModRef::None);
            assert!(admit(&mut i, full, false, 0).unwrap().is_some(), "the full copy is still taken");
        }
        run_until_idle(&s2, &up);
        assert_eq!(s2.status().history[0].result, "ok");
        // Once a copy went out, a later one of the same run is skipped.
        let mut i = s2.inner.lock().unwrap();
        let again = make_job("tm-original", "original.tm-exchange.com", "B.Replay.Gbx", "A".into(), None, "folder", replay_bytes("other", true), ModRef::None);
        assert_eq!(admit(&mut i, again, false, 0), Ok(None));
    }

    #[test]
    fn own_map_runs_are_skipped_only_when_tmx_does_not_know_the_map() {
        use serde_json::json;
        // The sample map's author is "JensTas": a run driven by that login is on the driver's own map.
        let own = crate::gbx::tests::replay_sample("JensTas", "Jens");
        let other = crate::gbx::tests::replay_sample("someoneelse", "X");
        let empty = |_: &str| Ok(json!({"More": false, "Results": []}));
        let known = |_: &str| Ok(json!({"More": false, "Results": [{"TrackId": 1}]}));
        let broken = |_: &str| Err("status code 503".to_string());
        let asked = std::cell::RefCell::new(String::new());
        let spy = |u: &str| {
            *asked.borrow_mut() = u.to_string();
            Ok(json!({"Results": []}))
        };
        assert!(unlisted_own_run("tmnf.exchange", &own, &empty), "own map, unknown to TMX: validation run");
        assert_eq!(*asked.borrow(), "");
        assert!(unlisted_own_run("tmuf.exchange", &own, &spy));
        assert_eq!(*asked.borrow(), "https://tmuf.exchange/api/tracks?uid=7GK45NEyMOif7S9jicImvQNz7gf&fields=TrackId&count=1");
        assert!(!unlisted_own_run("tmnf.exchange", &own, &known), "own map that is on TMX uploads");
        assert!(!unlisted_own_run("tmnf.exchange", &own, &broken), "lookup failed: upload, TMX decides");
        assert!(!unlisted_own_run("tmnf.exchange", &other, &empty), "someone else's map is never looked up");
        assert!(!unlisted_own_run("nations.tm-exchange.com", &own, &empty), "other exchanges: unchanged");
    }

    #[test]
    fn first_enable_needs_confirm() {
        let (_t, s) = svc();
        assert_eq!(set_enabled(&s, "tmnf", true, false), Err("confirm".into()));
        assert!(!s.status().games[0].enabled);
        set_enabled(&s, "tmnf", true, true).unwrap();
        set_enabled(&s, "tmuf", true, false).unwrap();
        assert!(s.status().confirmed && s.status().games[1].enabled);
        assert!(set_enabled(&s, "tm2020", true, true).is_err());
        assert!(load_config(&s.cfg_path).enabled("tmuf"));
    }

    // ------------------------------------------------------------ the fake mod bridge

    struct FakeMod {
        port: u16,
        results: Arc<Mutex<Vec<serde_json::Value>>>,
        queue: Arc<Mutex<Vec<serde_json::Value>>>,
    }

    fn fake_mod(allowed: Arc<AtomicBool>) -> FakeMod {
        let results = Arc::new(Mutex::new(vec![]));
        let queue = Arc::new(Mutex::new(vec![]));
        let (r2, q2) = (results.clone(), queue.clone());
        let port = serve(Arc::new(move |m: &str, t: &str, head: &str, body: &[u8]| {
            let key_ok = head.to_ascii_lowercase().contains("x-tmx-key: k1");
            let path = t.split('?').next().unwrap();
            match (m, path) {
                ("GET", "/v1/ping") => (200, br#"{"ok":true,"mod":"1.1.1"}"#.to_vec()),
                ("POST", "/v1/pair") => {
                    if allowed.load(Ordering::SeqCst) {
                        (200, br#"{"ok":true,"key":"k1"}"#.to_vec())
                    } else {
                        (200, br#"{"ok":false,"status":"pending"}"#.to_vec())
                    }
                }
                _ if !key_ok => (401, br#"{"ok":false}"#.to_vec()),
                ("GET", "/v1/next") => {
                    let q = q2.lock().unwrap();
                    (200, serde_json::json!({ "ok": true, "upload": q.first().cloned() }).to_string().into_bytes())
                }
                ("GET", "/v1/file") => (200, replay_bytes("FROMMOD", true)),
                ("POST", "/v1/result") => {
                    let v: serde_json::Value = serde_json::from_slice(body).unwrap();
                    q2.lock().unwrap().retain(|j: &serde_json::Value| j["id"] != v["id"]);
                    r2.lock().unwrap().push(v);
                    (200, br#"{"ok":true}"#.to_vec())
                }
                _ => (404, b"{}".to_vec()),
            }
        }));
        FakeMod { port, results, queue }
    }

    #[test]
    fn mod_bridge_pairing_jobs_and_results() {
        let allowed = Arc::new(AtomicBool::new(false));
        let fm = fake_mod(allowed.clone());
        let c = ModClient::new(vec![1, fm.port]);
        let (port, ver) = c.find().unwrap();
        assert_eq!((port, ver.as_deref()), (fm.port, Some("1.1.1")));
        assert_eq!(c.pair(port), Ok(None), "waits for Allow in the game");
        allowed.store(true, Ordering::SeqCst);
        let key = c.pair(port).unwrap().unwrap();
        assert_eq!(c.next(port, "wrong", 0), Ok(Next::Unauthorized));
        assert_eq!(c.next(port, &key, 0), Ok(Next::Empty));
        // The mod offers its queue's front until /v1/result: the two skips go first, then the upload.
        fm.queue.lock().unwrap().push(serde_json::json!({ "id": "2-56", "site": "tmuf", "trackId": 56, "mapName": "B", "fileName": "B.Replay.Gbx", "timeMs": 1, "verified": true }));
        fm.queue.lock().unwrap().push(serde_json::json!({ "id": "3-57", "site": "tmnf", "trackId": 57, "mapName": "C", "fileName": "C.Replay.Gbx", "timeMs": 1, "verified": false }));
        fm.queue.lock().unwrap().push(serde_json::json!({ "id": "1-55", "site": "tmnf", "trackId": 55, "mapName": "A01-Race", "fileName": "A01.Replay.Gbx", "timeMs": 25120, "verified": true }));

        let (_t, s) = svc();
        set_enabled(&s, "tmnf", true, true).unwrap();
        s.inner.lock().unwrap().cfg.mod_key = key.clone();
        let ex = fake_exchange(0);
        let up = HttpUploader { port: ex.port, signed_in: AtomicBool::new(true) };
        // Pull everything the mod offers, like mod_loop does.
        for _ in 0..3 {
            let Next::Job(j) = c.next(port, &key, 0).unwrap() else { panic!("job expected") };
            let bytes = c.file(port, &key, &j.id);
            if let Some((p, id, ok, d)) = take_mod_job(&s, port, j, bytes) {
                c.result(p, &key, &id, ok, &d).unwrap();
            }
        }
        // The same job offered again (still in the mod's queue) is not taken twice.
        let Next::Job(again) = c.next(port, &key, 0).unwrap() else { panic!() };
        assert_eq!(again.id, "1-55");
        assert!(take_mod_job(&s, port, again, Ok(vec![])).is_none());
        assert_eq!(s.status().queue.len(), 1);
        for (p, id, ok, d) in run_until_idle(&s, &up) {
            c.result(p, &key, &id, ok, &d).unwrap();
        }
        let res = fm.results.lock().unwrap().clone();
        let by = |id: &str| res.iter().find(|r| r["id"] == id).cloned().unwrap();
        assert_eq!(by("1-55")["ok"], true);
        assert_eq!(by("2-56")["ok"], false, "TMUF auto-upload is off");
        assert!(by("2-56")["detail"].as_str().unwrap().contains("off in TM Horizon"));
        assert!(by("3-57")["detail"].as_str().unwrap().contains("could not be matched"));
        assert!(fm.queue.lock().unwrap().is_empty(), "every job got its result");
        let h = s.status().history;
        assert_eq!(h.iter().filter(|h| h.result == "ok").count(), 1);
        assert_eq!(h.iter().find(|h| h.result == "ok").unwrap().map, "A01-Race");
    }

    #[test]
    fn handover_endpoint() {
        let last = HistoryEntry { at: 5, game: "tmnf".into(), site: "tmnf.exchange".into(), map: "A01".into(), time_ms: Some(1), source: "mod".into(), result: "ok".into(), detail: "Uploaded".into(), link: Some("https://tmnf.exchange/trackshow/1".into()) };
        let body = handover_json("0.3.0", true, &["tmnf.exchange".into()], Some(&last));
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["app"], "tm-horizon");
        assert_eq!(v["uploading"], true);
        assert_eq!(v["last"]["ok"], true);
        assert_eq!(v["last"]["link"], "https://tmnf.exchange/trackshow/1");
        // Rebound host names are refused; only GET /v1/uploader exists.
        let f = || "{}".to_string();
        assert!(handover_answer("GET /v1/uploader HTTP/1.1\r\nHost: evil.example:27321\r\n\r\n", &f).starts_with("HTTP/1.1 403"));
        assert!(handover_answer("GET /v1/other HTTP/1.1\r\nHost: 127.0.0.1:27321\r\n\r\n", &f).starts_with("HTTP/1.1 404"));
        assert!(handover_answer("GET /v1/uploader HTTP/1.1\r\nhost: localhost:27321\r\n\r\n", &f).starts_with("HTTP/1.1 200"));
        // A real listener on a free port; dropping it stops answering.
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let free = probe.local_addr().unwrap().port();
        drop(probe);
        let h = Handover::start(&[free], Arc::new(move || body.clone())).unwrap();
        let r: serde_json::Value = ureq::get(&format!("http://127.0.0.1:{}/v1/uploader", h.port)).call().unwrap().into_json().unwrap();
        assert_eq!(r["sites"][0], "tmnf.exchange");
        drop(h);
        std::thread::sleep(Duration::from_millis(400));
        assert!(ureq::get(&format!("http://127.0.0.1:{free}/v1/uploader")).timeout(Duration::from_millis(500)).call().is_err());
    }

    #[test]
    fn folder_scan_and_host_log() {
        let t = tempfile::tempdir().unwrap();
        let dirs = watch_dirs(t.path());
        std::fs::create_dir_all(&dirs[0]).unwrap();
        let old = dirs[1].join("old.Replay.Gbx");
        std::fs::write(&old, "x").unwrap();
        let since = now_ms() + 1;
        std::thread::sleep(Duration::from_millis(30));
        let new = dirs[0].join("A01(00'25''12).Replay.Gbx");
        std::fs::write(&new, "x").unwrap();
        std::fs::write(dirs[0].join("note.txt"), "x").unwrap();
        let mut seen = HashSet::new();
        assert!(scan_new(&dirs, since, now_ms(), &mut seen).is_empty(), "still being written (< 2 s)");
        let later = now_ms() + 3000;
        assert_eq!(scan_new(&dirs, since, later, &mut seen), vec![new.clone()]);
        assert!(scan_new(&dirs, since, later, &mut seen).is_empty(), "only once");
        let log = "12:00:01.123 [info] host: event: map loaded\n12:00:31.500 [info] host: event: replay saved by eswc-autosave: C:\\Games\\TMNESWC\\GameData\\Tracks\\Replays\\A01 TMX.Replay.Gbx\r\nevent: replay saved by game: D:\\r.Replay.Gbx\n";
        assert_eq!(parse_host_events(log), vec![("eswc-autosave".to_string(), "C:\\Games\\TMNESWC\\GameData\\Tracks\\Replays\\A01 TMX.Replay.Gbx".to_string()), ("game".to_string(), "D:\\r.Replay.Gbx".to_string())]);
    }

    #[test]
    fn unreadable_replay_is_tried_again_then_noted() {
        let (_t, s) = svc();
        let t = tempfile::tempdir().unwrap();
        let dirs = watch_dirs(t.path());
        std::fs::create_dir_all(&dirs[0]).unwrap();
        let since = now_ms().saturating_sub(1000);
        let f = dirs[0].join("Kiemmas_A01.Replay.Gbx");
        std::fs::write(&f, "x").unwrap();
        let later = now_ms() + 3000;
        let mut seen = HashSet::new();
        assert_eq!(scan_new(&dirs, since, later, &mut seen), vec![f.clone()]);
        s.inner.lock().unwrap().seen = seen;
        // not readable right now: forgotten, so the next scan finds it again
        s.unreadable("tmo", &f, "folder", later);
        let mut seen = std::mem::take(&mut s.inner.lock().unwrap().seen);
        assert_eq!(scan_new(&dirs, since, later, &mut seen), vec![f.clone()], "tried again");
        assert!(s.inner.lock().unwrap().cfg.history.is_empty(), "no noise while it is still fresh");
        // two minutes later and still unreadable: a history line, and it stays seen
        s.inner.lock().unwrap().seen = seen;
        s.unreadable("tmo", &f, "folder", now_ms() + 10 * 60_000);
        assert_eq!(s.inner.lock().unwrap().cfg.history.len(), 1);
        assert_eq!(s.inner.lock().unwrap().cfg.history[0].result, "skipped");
        let mut seen = std::mem::take(&mut s.inner.lock().unwrap().seen);
        assert!(scan_new(&dirs, since, later, &mut seen).is_empty(), "not tried forever");
    }

    #[test]
    fn script_reports_only_codes() {
        let s = upload_script("n1", "A\"01.Replay.Gbx", Some("AAAA"));
        assert!(s.contains("tmhub-upload:") && s.contains("/api/replays/upload") && s.contains("__RequestVerificationToken"));
        assert!(s.contains(r#"NAME = "A\"01.Replay.Gbx""#), "file name is JSON-escaped");
        assert!(!s.contains("document.cookie"));
        assert!(upload_script("n1", "", None).contains("B64 = null"));
        let raw = |status: u16, no_token: bool| Raw { stage: "token".into(), status: Some(status), no_token, ..Default::default() };
        assert_eq!(check_verdict(&raw(401, false)), "signin", "TMX: 401 with a token on the page");
        assert_eq!(check_verdict(&raw(200, true)), "signin");
        assert_eq!(check_verdict(&raw(200, false)), "ok");
        assert_eq!(check_verdict(&raw(502, false)), "TMX answered 502");
    }
    // ------------------------------------------------------------ Forever replay folder + saved queue

    use crate::gbx::tests::replay_sample_run;

    /// Documents folder with the Forever replay folders; TMNF switched on since 0.
    fn forever_docs(svc: &Service, tmuf: bool) -> (tempfile::TempDir, Vec<PathBuf>) {
        let d = tempfile::tempdir().unwrap();
        let dirs = crate::tmxfolder::forever_dirs(d.path());
        std::fs::create_dir_all(&dirs[0]).unwrap();
        std::fs::create_dir_all(dirs[1].join("Downloaded")).unwrap();
        set_enabled(svc, "tmnf", true, true).unwrap();
        if tmuf {
            set_enabled(svc, "tmuf", true, true).unwrap();
        }
        let mut i = svc.inner.lock().unwrap();
        for g in i.cfg.games.values_mut() {
            g.since = 0;
        }
        drop(i);
        (d, dirs)
    }

    #[test]
    fn forever_folder_only_takes_own_replays() {
        let (_t, s) = svc();
        let (docs, dirs) = forever_docs(&s, false);
        let run = |login: &str, uid: &str, time: u32| replay_sample_run(login, login, "Stadium", uid, time);
        std::fs::write(dirs[0].join("Kunde_A01.Replay.gbx"), run("me", "UIDA", 25000)).unwrap();
        std::fs::write(dirs[1].join("A01(00'25''00).Replay.Gbx"), run("me", "UIDA", 24000)).unwrap();
        std::fs::write(dirs[1].join("B02(00'30''00)_other.Replay.Gbx"), run("them", "UIDB", 30000)).unwrap();
        std::fs::write(dirs[1].join("Downloaded").join("C03.Replay.Gbx"), run("me", "UIDC", 1000)).unwrap();
        let now = now_ms() + 10_000;
        // Order inside the folder is not guaranteed: the autosave teaches the login first on the
        // first pass, the root files need it. A second pass picks up what was skipped for lack of it.
        let n = s.scan_forever(docs.path(), now);
        assert!(n >= 1);
        let i = s.inner.lock().unwrap();
        assert_eq!(i.cfg.logins, vec!["me".to_string()]);
        let maps: Vec<_> = i.queue.jobs.iter().map(|j| j.map.as_str()).collect();
        assert!(maps.iter().all(|m| !m.starts_with("C03") && !m.starts_with("B02")), "{maps:?}");
        assert!(i.queue.jobs.iter().all(|j| j.game == "tmnf" && j.source == "folder" && j.site == "tmnf.exchange"));
        assert!(i.cfg.history.iter().any(|h| h.result == "skipped" && h.detail.contains("Not your replay") && h.map.starts_with("B02")));
        assert!(i.queue.jobs.iter().any(|j| j.map.starts_with("A01(00'25''00)") || j.file_name.starts_with("Kunde_A01")));
        drop(i);
        // Nothing twice.
        assert_eq!(s.scan_forever(docs.path(), now), 0);
    }

    #[test]
    fn forever_folder_game_follows_the_switches() {
        let (_t, s) = svc();
        let (docs, dirs) = forever_docs(&s, true);
        std::fs::write(dirs[0].join("Kunde_Snow.Replay.gbx"), replay_sample_run("me", "me", "Snow", "UIDS", 40000)).unwrap();
        std::fs::write(dirs[0].join("Kunde_Stad.Replay.gbx"), replay_sample_run("me", "me", "Stadium", "UIDT", 41000)).unwrap();
        assert_eq!(s.scan_forever(docs.path(), now_ms() + 10_000), 2);
        let i = s.inner.lock().unwrap();
        let by = |m: &str| i.queue.jobs.iter().find(|j| j.file_name.contains(m)).unwrap().game.clone();
        assert_eq!((by("Snow"), by("Stad")), ("tmuf".to_string(), "tmnf".to_string()));
    }

    #[test]
    fn folder_and_mod_copy_of_one_run_upload_once() {
        let (_t, s) = svc();
        let (docs, dirs) = forever_docs(&s, false);
        let bytes = replay_sample_run("me", "me", "Stadium", "UIDX", 22222);
        std::fs::write(dirs[0].join("Kunde_X.Replay.gbx"), &bytes).unwrap();
        assert_eq!(s.scan_forever(docs.path(), now_ms() + 10_000), 1);
        // The mod offers the same file ...
        let job = ModJob { id: "m1".into(), site: "tmnf".into(), map_name: "X".into(), file_name: "X.Replay.Gbx".into(), time_ms: 22222, verified: true, ..Default::default() };
        let tell = take_mod_job(&s, 27311, job.clone(), Ok(bytes.clone())).unwrap();
        assert!(!tell.2 && tell.3.contains("already"));
        // ... or the same run as another byte stream (the mod re-writes the file).
        let mut other = bytes.clone();
        other.extend_from_slice(b"tail");
        let job2 = ModJob { id: "m2".into(), ..job.clone() };
        assert!(take_mod_job(&s, 27311, job2, Ok(other)).is_some());
        assert_eq!(s.inner.lock().unwrap().queue.jobs.len(), 1);
        // Once uploaded, the run is handled for good, in either order.
        let up = HttpUploader { port: fake_exchange(0).port, signed_in: AtomicBool::new(true) };
        run_until_idle(&s, &up);
        let mut i = s.inner.lock().unwrap();
        assert!(i.queue.jobs.is_empty());
        let again = make_job("tmnf", "tmnf.exchange", "Z.Replay.Gbx", "Z".into(), None, "mod", bytes, ModRef::None);
        assert_eq!(admit(&mut i, again, false, 0), Ok(None));
    }

    #[test]
    fn pending_uploads_survive_a_restart() {
        let cfg = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let bytes = replay_sample_run("me", "me", "Stadium", "UIDQ", 33333);
        {
            let s = Service::with_dirs(cfg.path(), data.path());
            set_enabled(&s, "tmnf", true, true).unwrap();
            // A replay the mod handed over (only in memory), one from a file.
            let job = ModJob { id: "m9".into(), site: "tmnf".into(), map_name: "Q".into(), file_name: "Q.Replay.Gbx".into(), time_ms: 33333, verified: true, ..Default::default() };
            assert!(take_mod_job(&s, 27311, job, Ok(bytes.clone())).is_none());
            let mut i = s.inner.lock().unwrap();
            i.queue.jobs[0].state = "retry".into();
            i.queue.jobs[0].attempts = 1;
            s.save(&i);
        }
        // New process: same folders.
        let s = Service::with_dirs(cfg.path(), data.path());
        let i = s.inner.lock().unwrap();
        assert_eq!(i.queue.jobs.len(), 1);
        let j = &i.queue.jobs[0];
        assert_eq!((j.map.as_str(), j.state.as_str(), j.attempts, j.source.as_str()), ("Q", "retry", 1, "mod"));
        assert_eq!(&**j.bytes, &bytes[..]);
        assert!(i.pulled.contains("m9"), "the mod's re-offer is not taken a second time");
        assert!(i.cfg.enabled("tmnf"));
        drop(i);
        // It goes up after the restart, with no mod around.
        let up = HttpUploader { port: fake_exchange(0).port, signed_in: AtomicBool::new(true) };
        s.inner.lock().unwrap().queue.jobs[0].due_ms = 0;
        let tells = run_until_idle(&s, &up);
        assert_eq!(tells.len(), 1, "the mod hears the result once it is back");
        assert!(s.inner.lock().unwrap().queue.jobs.is_empty());
        // Finished jobs leave the saved queue and the cache.
        let s2 = Service::with_dirs(cfg.path(), data.path());
        assert!(s2.inner.lock().unwrap().queue.jobs.is_empty());
        assert_eq!(std::fs::read_dir(data.path().join("cache")).unwrap().count(), 0);
    }

    // ------------------------------------------------------------ crash / power loss, switch off (tester 2026-12-09)

    /// A legacy game's install with its replay folders, the game switched on a minute ago.
    fn legacy_setup(s: &Service, game: &str) -> (tempfile::TempDir, Vec<PathBuf>) {
        let d = tempfile::tempdir().unwrap();
        let dirs = watch_dirs(d.path());
        for x in &dirs {
            std::fs::create_dir_all(x).unwrap();
        }
        set_enabled(s, game, true, true).unwrap();
        let mut i = s.inner.lock().unwrap();
        i.cfg.games.get_mut(game).unwrap().since = now_ms() - 60_000;
        i.folders.insert(game.into(), vec![d.path().to_path_buf()]);
        s.save(&i);
        (d, dirs)
    }

    fn run(uid: &str, time: u32) -> Vec<u8> {
        replay_sample_run("me", "me", "Stadium", uid, time)
    }

    /// A new process on the same folders, after the old one was killed (no exit code ran: `forget`).
    fn restart(old: Service, cfg: &Path, data: &Path, folders: &[(&str, &Path)]) -> Service {
        std::mem::forget(old);
        let s = Service::with_dirs(cfg, data);
        for (g, p) in folders {
            s.inner.lock().unwrap().folders.insert(g.to_string(), vec![p.to_path_buf()]);
        }
        s
    }

    /// Writes a replay file as if it had been saved `ms_ago` milliseconds ago.
    fn put_aged(p: &Path, bytes: &[u8], ms_ago: u64) {
        std::fs::write(p, bytes).unwrap();
        let f = std::fs::File::options().write(true).open(p).unwrap();
        f.set_modified(std::time::SystemTime::now() - Duration::from_millis(ms_ago)).unwrap();
    }

    #[test]
    fn an_unconfirmed_replay_of_an_old_game_is_left_to_the_folder() {
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let s = Service::with_dirs(cfg.path(), data.path());
        let (_inst, _dirs) = legacy_setup(&s, "tm-original");
        let j = ModJob { id: "a-1".into(), site: "tmo".into(), map_name: "RaceA3".into(), time_ms: 33_300, ..Default::default() };
        let (_, _, ok, text) = take_mod_job(&s, 27311, j, Ok(run("UA", 33_300))).unwrap();
        assert!(ok && text.contains("replay folder"));
        assert!(s.status().history.is_empty() && s.status().queue.is_empty(), "no line that says it was not uploaded");
    }

    #[test]
    fn a_smoothed_copy_from_tmvs_never_goes_up() {
        assert!(is_tmvs_copy("A01-Race_me(00'24''56) (TMVS smooth).Replay.Gbx") && is_tmvs_copy("A (TMVS smooth 2).Replay.Gbx"));
        assert!(!is_tmvs_copy("player_Smooth MiniLol #016.Replay.gbx"));
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let ex = fake_exchange(0);
        let up = HttpUploader { port: ex.port, signed_in: AtomicBool::new(true) };
        let s = Service::with_dirs(cfg.path(), data.path());
        let (_inst, dirs) = legacy_setup(&s, "tm-original");
        let name = "A (TMVS smooth).Replay.Gbx";
        put_aged(&dirs[0].join(name), &run("UA", 11_000), 5_000);
        s.scan_legacy(now_ms());
        assert!(s.status().queue.is_empty());
        for source in ["folder", "manual"] {
            assert_eq!(s.enqueue_bytes("tm-original", name, run("UA", 11_000), source, None), Err(TMVS_COPY.into()));
        }
        // One that an older version left in the saved queue.
        let j = make_job("tm-original", "original.tm-exchange.com", name, "A".into(), None, "folder", run("UB", 12_000), ModRef::None);
        s.inner.lock().unwrap().queue.push(j, 0).unwrap();
        run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 0);
        assert!(s.status().queue.is_empty());
        assert_eq!(s.status().history[0].detail, TMVS_COPY);
    }

    #[test]
    fn every_copy_of_the_game_is_watched() {
        // Two TMO folders here, only the one Play starts was looked at: runs in the other never went up, silently.
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let s = Service::with_dirs(cfg.path(), data.path());
        let (first, _) = legacy_setup(&s, "tm-original");
        let second = tempfile::tempdir().unwrap();
        let dirs = watch_dirs(second.path());
        std::fs::create_dir_all(&dirs[0]).unwrap();
        let both = copies_of([first.path(), second.path(), first.path()].iter().map(|p| p.to_path_buf()));
        assert_eq!(both.len(), 2, "each folder once");
        s.inner.lock().unwrap().folders.insert("tm-original".into(), both);
        put_aged(&dirs[0].join("me_A.Replay.Gbx"), &run("UA", 11_000), 5_000);
        assert_eq!(s.scan_legacy(now_ms()), 1);
        assert_eq!(s.status().queue[0].game, "tm-original");
        assert_eq!(s.status().games.iter().find(|g| g.game == "tm-original").unwrap().folder.as_deref(), Some(first.path().to_string_lossy().as_ref()));
    }

    #[test]
    fn a_clock_that_was_ahead_does_not_hide_new_replays() {
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let s = Service::with_dirs(cfg.path(), data.path());
        let (_inst, dirs) = legacy_setup(&s, "tm-original");
        s.inner.lock().unwrap().cfg.games.get_mut("tm-original").unwrap().scanned = now_ms() + 2 * 3_600_000;
        put_aged(&dirs[0].join("me_A.Replay.Gbx"), &run("UA", 11_000), 5_000);
        assert_eq!(s.scan_legacy(now_ms()), 1);
        assert_eq!(s.scan_legacy(now_ms()), 0, "once");
        assert!(s.inner.lock().unwrap().cfg.games["tm-original"].scanned <= now_ms());
    }

    #[test]
    fn a_crash_or_power_loss_never_uploads_old_replays_again() {
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let ex = fake_exchange(0);
        let up = HttpUploader { port: ex.port, signed_in: AtomicBool::new(true) };
        let s = Service::with_dirs(cfg.path(), data.path());
        let (inst, dirs) = legacy_setup(&s, "tm-original");
        // Three runs in the folders, one also named by the Horizon Host's log.
        for (n, (uid, t)) in [("U1", 11_000), ("U2", 12_000), ("U3", 13_000)].iter().enumerate() {
            put_aged(&dirs[n].join(format!("{uid}.Replay.Gbx")), &run(uid, *t), 10_000);
        }
        let logs = inst.path().join("horizon").join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("host.log"), format!("event: replay saved by eswc-autosave: {}\n", dirs[0].join("U1.Replay.Gbx").display())).unwrap();
        assert_eq!(s.scan_legacy(now_ms()), 4, "three files, one of them twice (folder + log), one job each");
        assert_eq!(s.inner.lock().unwrap().queue.jobs.len(), 3);
        run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 3);
        let history = s.status().history.len();

        // Killed (reboot, empty battery): no exit code runs. Everything needed is on disk already.
        let s = restart(s, cfg.path(), data.path(), &[("tm-original", inst.path())]);
        assert_eq!(s.scan_legacy(now_ms()), 0, "nothing is new after the restart");
        run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 3, "no upload burst");
        assert_eq!(s.status().history.len(), history, "no new lines either");

        // Either guard alone is enough: the saved watermark without the handled list ...
        let mut c = load_config(&s.cfg_path);
        let done = std::mem::take(&mut c.done);
        save_config(&s.cfg_path, &c).unwrap();
        let s = restart(s, cfg.path(), data.path(), &[("tm-original", inst.path())]);
        assert_eq!(s.scan_legacy(now_ms()), 0);
        // ... and the handled list without the watermark (a config of 0.5.6, which had none).
        let mut c = load_config(&s.cfg_path);
        c.games.get_mut("tm-original").unwrap().scanned = 0;
        c.done = done;
        save_config(&s.cfg_path, &c).unwrap();
        let s = restart(s, cfg.path(), data.path(), &[("tm-original", inst.path())]);
        s.scan_legacy(now_ms());
        run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 3);
        assert!(s.inner.lock().unwrap().queue.jobs.is_empty());

        // A replay written while TM Horizon was not running is new and goes up once.
        std::thread::sleep(Duration::from_millis(700));
        put_aged(&dirs[1].join("U4.Replay.Gbx"), &run("U4", 14_000), 2_100);
        let s = restart(s, cfg.path(), data.path(), &[("tm-original", inst.path())]);
        assert_eq!(s.scan_legacy(now_ms()), 1);
        run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn a_restart_does_not_repeat_skipped_forever_replays() {
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let s = Service::with_dirs(cfg.path(), data.path());
        let (docs, dirs) = forever_docs(&s, false);
        std::fs::write(dirs[0].join("Kunde_A.Replay.gbx"), run("UA", 21_000)).unwrap();
        std::fs::write(dirs[1].join("B(00'30''00)_other.Replay.Gbx"), replay_sample_run("them", "them", "Stadium", "UB", 30_000)).unwrap();
        s.scan_forever(docs.path(), now_ms() + 10_000);
        s.scan_forever(docs.path(), now_ms() + 10_000);
        let up = HttpUploader { port: fake_exchange(0).port, signed_in: AtomicBool::new(true) };
        run_until_idle(&s, &up);
        let before = s.status().history.clone();
        assert_eq!(before.iter().filter(|h| h.result == "ok").count(), 1);
        assert_eq!(before.iter().filter(|h| h.detail.contains("Not your replay")).count(), 1);
        let s = restart(s, cfg.path(), data.path(), &[]);
        assert_eq!(s.scan_forever(docs.path(), now_ms() + 10_000), 0);
        assert_eq!(s.status().history.len(), before.len(), "the other player's replay is not noted again");
    }

    #[test]
    fn a_crash_between_history_and_queue_file_does_not_upload_twice() {
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let s = Service::with_dirs(cfg.path(), data.path());
        set_enabled(&s, "tm-sunrise", true, true).unwrap();
        let bytes = run("US", 15_000);
        {
            let mut i = s.inner.lock().unwrap();
            admit(&mut i, make_job("tm-sunrise", "sunrise.tm-exchange.com", "S.Replay.Gbx", "S".into(), None, "folder", bytes.clone(), ModRef::None), false, now_ms()).unwrap();
            s.save(&i);
            // The upload went through and the config with the handled replay was written; the queue file was not.
            i.cfg.mark_done(&sha256(&bytes));
            save_config(&s.cfg_path, &i.cfg).unwrap();
        }
        let s = restart(s, cfg.path(), data.path(), &[]);
        assert!(s.inner.lock().unwrap().queue.jobs.is_empty(), "the saved job is recognised as handled");
        // The same check right before an upload (a job queued while its other copy went out).
        let ex = fake_exchange(0);
        let up = HttpUploader { port: ex.port, signed_in: AtomicBool::new(true) };
        {
            let mut i = s.inner.lock().unwrap();
            let j = make_job("tm-sunrise", "sunrise.tm-exchange.com", "T.Replay.Gbx", "T".into(), None, "mod", run("UT", 16_000), ModRef::Bridge { port: 27311, id: "m5".into(), told: false });
            let sha = j.sha.clone();
            admit(&mut i, j, false, 0).unwrap();
            i.cfg.mark_done(&sha);
        }
        let tells = run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 0);
        assert_eq!(tells, vec![(27311, "m5".to_string(), false, "TM Horizon already has this replay".to_string())]);
    }

    #[test]
    fn a_damaged_config_falls_back_to_the_last_good_save() {
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let s = Service::with_dirs(cfg.path(), data.path());
        let (inst, dirs) = legacy_setup(&s, "tm-original");
        std::fs::write(dirs[0].join("U1.Replay.Gbx"), run("U1", 11_000)).unwrap();
        s.scan_legacy(now_ms() + 5_000);
        run_until_idle(&s, &HttpUploader { port: fake_exchange(0).port, signed_in: AtomicBool::new(true) });
        let good = load_config(&s.cfg_path);
        assert!(good.games["tm-original"].scanned > 0 && !good.done.is_empty());
        // The copy is one save behind (here: before the upload was noted), its watermark already covers the file.
        // Power loss in the middle of a write: half a file.
        let bytes = std::fs::read(&s.cfg_path).unwrap();
        std::fs::write(&s.cfg_path, &bytes[..bytes.len() / 2]).unwrap();
        assert_eq!(load_config_checked(&s.cfg_path).1, CfgState::Backup);
        let s = restart(s, cfg.path(), data.path(), &[("tm-original", inst.path())]);
        let c = s.inner.lock().unwrap().cfg.clone();
        assert!(c.enabled("tm-original"), "the switch survives");
        assert_eq!(c.games["tm-original"].since, good.games["tm-original"].since);
        assert!(c.games["tm-original"].scanned > 0, "so does the watermark");
        assert_eq!(s.scan_legacy(now_ms() + 5_000), 0);
        assert_eq!(load_config_checked(&s.cfg_path).1, CfgState::Loaded, "repaired on disk");
        // The file missing (the power went between the two renames of a save): the copy is used.
        std::fs::remove_file(&s.cfg_path).unwrap();
        assert_eq!(load_config_checked(&s.cfg_path).1, CfgState::Backup);
    }

    #[test]
    fn a_damaged_config_without_a_good_copy_switches_everything_off() {
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let ex = fake_exchange(0);
        let up = HttpUploader { port: ex.port, signed_in: AtomicBool::new(true) };
        let s = Service::with_dirs(cfg.path(), data.path());
        let (inst, dirs) = legacy_setup(&s, "tm-original");
        for n in 0..3 {
            std::fs::write(dirs[0].join(format!("old{n}.Replay.Gbx")), run(&format!("O{n}"), 10_000 + n)).unwrap();
        }
        // One of them was still waiting in the queue (signed out).
        {
            let mut i = s.inner.lock().unwrap();
            admit(&mut i, make_job("tm-original", "original.tm-exchange.com", "old0.Replay.Gbx", "old0".into(), None, "folder", run("O0", 10_000), ModRef::None), false, now_ms()).unwrap();
            s.save(&i);
        }
        // Both copies damaged: zeros (a disk that cached the write) and nothing readable.
        for (p, b) in [(s.cfg_path.clone(), vec![0u8; 300]), (backup_path(&s.cfg_path), b"{\"games\":".to_vec())] {
            std::fs::write(p, b).unwrap();
        }
        let s = restart(s, cfg.path(), data.path(), &[("tm-original", inst.path())]);
        {
            let i = s.inner.lock().unwrap();
            assert!(!i.cfg.any_enabled(), "every switch off, never 'everything is new'");
            assert!(i.queue.jobs.is_empty(), "the waiting job is dropped, not uploaded");
            assert!(i.cfg.history.iter().any(|h| h.detail == DAMAGED));
            assert!(i.cfg.history.iter().any(|h| h.detail == SWITCHED_OFF && h.map == "old0"), "{:?}", i.cfg.history);
        }
        let mut keep = s.cfg_path.as_os_str().to_owned();
        keep.push(".damaged");
        assert_eq!(std::fs::read(PathBuf::from(keep)).unwrap(), vec![0u8; 300], "the broken file is kept for a report");
        assert_eq!(s.scan_legacy(now_ms() + 5_000), 0);
        run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 0);
        // Turned on again: only replays from then on.
        set_enabled(&s, "tm-original", true, true).unwrap();
        assert_eq!(s.scan_legacy(now_ms() + 5_000), 0, "the old files stay old");
        run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn switching_off_stops_every_path_at_once() {
        let ex = fake_exchange(0);
        let up = HttpUploader { port: ex.port, signed_in: AtomicBool::new(true) };
        let (_t, s) = svc();
        let (_inst, dirs) = legacy_setup(&s, "tm-original");
        set_enabled(&s, "tmnf", true, true).unwrap();
        // 1. Waiting jobs: dropped with a line, the mod's job is answered on its next offer.
        std::fs::write(dirs[0].join("A.Replay.Gbx"), run("UA", 11_000)).unwrap();
        assert_eq!(s.scan_legacy(now_ms() + 5_000), 1);
        let mj = ModJob { id: "m7".into(), site: "tmnf".into(), map_name: "M".into(), file_name: "M.Replay.Gbx".into(), time_ms: 17_000, verified: true, ..Default::default() };
        assert!(take_mod_job(&s, 27311, mj.clone(), Ok(run("UM", 17_000))).is_none());
        set_enabled(&s, "tm-original", false, false).unwrap();
        set_enabled(&s, "tmnf", false, false).unwrap();
        {
            let i = s.inner.lock().unwrap();
            assert!(i.queue.jobs.is_empty());
            assert_eq!(i.cfg.history.iter().filter(|h| h.detail == SWITCHED_OFF).count(), 2);
            assert!(!i.pulled.contains("m7"));
        }
        let tell = take_mod_job(&s, 27311, mj, Ok(run("UM", 17_000))).unwrap();
        assert!(!tell.2 && tell.3.contains("off in TM Horizon"), "{tell:?}");
        // 2. Automatic sources queue nothing; "Upload replay..." by hand still works.
        std::fs::write(dirs[0].join("B.Replay.Gbx"), run("UB", 12_000)).unwrap();
        assert_eq!(s.scan_legacy(now_ms() + 5_000), 0);
        assert_eq!(s.enqueue_bytes("tm-original", "B.Replay.Gbx", run("UB", 12_000), "folder", None), Err(SWITCHED_OFF.into()));
        assert_eq!(s.enqueue_bytes("tm-original", "B.Replay.Gbx", run("UB", 12_000), "host", None), Err(SWITCHED_OFF.into()));
        run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 0);
        assert!(s.enqueue_bytes("tm-original", "B.Replay.Gbx", run("UB", 12_000), "manual", None).is_ok());
        run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 1, "the manual upload");
        // 3. A job that got into the queue anyway (the switch went off while a scan or TMX lookup ran, without
        //    the switch-off clean-up) is dropped right before its upload, and the mod hears why.
        set_enabled(&s, "tmnf", true, true).unwrap();
        {
            let mut i = s.inner.lock().unwrap();
            admit(&mut i, make_job("tmnf", "tmnf.exchange", "R.Replay.Gbx", "R".into(), None, "mod", run("UR", 18_000), ModRef::Bridge { port: 27311, id: "m8".into(), told: false }), false, 0).unwrap();
            i.cfg.games.get_mut("tmnf").unwrap().enabled = false;
        }
        let tells = run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 1);
        assert_eq!(tells.len(), 1);
        assert!(tells[0].3.contains("off in TM Horizon"));
        // 4. Saved jobs of a game that is off at the next start are dropped, not uploaded.
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let s = Service::with_dirs(cfg.path(), data.path());
        set_enabled(&s, "tm-sunrise", true, true).unwrap();
        {
            let mut i = s.inner.lock().unwrap();
            admit(&mut i, make_job("tm-sunrise", "sunrise.tm-exchange.com", "Q.Replay.Gbx", "Q".into(), None, "folder", run("UQ", 19_000), ModRef::None), false, now_ms()).unwrap();
            s.save(&i);
            i.cfg.games.get_mut("tm-sunrise").unwrap().enabled = false;
            save_config(&s.cfg_path, &i.cfg).unwrap();
        }
        let s = restart(s, cfg.path(), data.path(), &[]);
        assert!(s.inner.lock().unwrap().queue.jobs.is_empty());
        run_until_idle(&s, &up);
        assert_eq!(ex.uploads.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_switched_off_forever_game_gets_nothing_from_the_other() {
        // TMNF off, TMUF on: TMNF's Stadium replays are not sent to TMUF-X instead ...
        let (_t, s) = svc();
        let (docs, dirs) = forever_docs(&s, true);
        set_enabled(&s, "tmnf", false, false).unwrap();
        std::fs::write(dirs[0].join("Kunde_Stad.Replay.gbx"), replay_sample_run("me", "me", "Stadium", "UIDT", 41_000)).unwrap();
        std::fs::write(dirs[0].join("Kunde_Snow.Replay.gbx"), replay_sample_run("me", "me", "Snow", "UIDS", 40_000)).unwrap();
        assert_eq!(s.scan_forever(docs.path(), now_ms() + 10_000), 1);
        {
            let i = s.inner.lock().unwrap();
            assert_eq!(i.queue.jobs[0].game, "tmuf");
            assert!(i.cfg.history.iter().any(|h| h.detail.contains("TMNF upload is off")));
        }
        // ... and a TMUF replay whose track is not on TMUF-X does not get the second try on TMNF-X.
        let up = SiteUploader { has_track: vec!["tmnf.exchange"], asked: Mutex::new(vec![]) };
        run_until_idle(&s, &up);
        assert_eq!(*up.asked.lock().unwrap(), vec!["tmuf.exchange"]);
        assert_eq!(s.status().history[0].result, "refused");
        // TMNF never switched on (a TMUF-only player): the second try stays.
        let (_t2, s2) = svc();
        set_enabled(&s2, "tmuf", true, true).unwrap();
        {
            let mut i = s2.inner.lock().unwrap();
            admit(&mut i, make_job("tmuf", "tmuf.exchange", "N.Replay.Gbx", "N".into(), None, "folder", run("UN", 42_000), ModRef::None), false, 0).unwrap();
        }
        let up = SiteUploader { has_track: vec!["tmnf.exchange"], asked: Mutex::new(vec![]) };
        run_until_idle(&s2, &up);
        assert_eq!(*up.asked.lock().unwrap(), vec!["tmuf.exchange", "tmnf.exchange"]);
        assert_eq!(s2.status().history[0].result, "ok");
    }

    #[test]
    fn the_handover_says_which_games_are_on_also_when_none_is() {
        let mut c = Config::default();
        let v: serde_json::Value = serde_json::from_str(&handover_of(&c)).unwrap();
        assert_eq!((v["app"].as_str(), v["uploading"].as_bool(), v["sites"].as_array().map(|a| a.len())), (Some("tm-horizon"), Some(false), Some(0)));
        c.games.insert("tm-original".into(), GameCfg { enabled: true, since: 1, scanned: 0, off_by_game: false });
        c.games.insert("tmnf".into(), GameCfg { enabled: false, since: 1, scanned: 0, off_by_game: false });
        c.add_history(HistoryEntry { at: 1, game: "tm-original".into(), site: "original.tm-exchange.com".into(), map: "A".into(), time_ms: None, source: "folder".into(), result: "ok".into(), detail: "Uploaded".into(), link: None });
        let v: serde_json::Value = serde_json::from_str(&handover_of(&c)).unwrap();
        assert_eq!(v["uploading"], true);
        assert_eq!(v["sites"], serde_json::json!(["original.tm-exchange.com"]));
        assert_eq!(v["last"]["map"], "A");
        c.games.get_mut("tm-original").unwrap().enabled = false;
        let v: serde_json::Value = serde_json::from_str(&handover_of(&c)).unwrap();
        assert!(v["last"].is_null(), "nothing about uploads while every switch is off");
    }

    // ------------------------------------------------------------ release check 2026-12-09: switch, crash, notices

    /// An exchange without network: takes a replay once, refuses the same run again like TMX does ("not faster
    /// than your current record"), counts every request per replay hash. Nothing leaves the PC.
    #[derive(Default)]
    struct MemExchange {
        sent: Mutex<Vec<String>>,
    }
    impl MemExchange {
        fn sends_of(&self, bytes: &[u8]) -> usize {
            let sha = sha256(bytes);
            self.sent.lock().unwrap().iter().filter(|s| **s == sha).count()
        }
        fn total(&self) -> usize {
            self.sent.lock().unwrap().len()
        }
    }
    impl Uploader for MemExchange {
        fn check(&self, _host: &str) -> Result<Raw, String> {
            Ok(Raw { stage: "token".into(), status: Some(200), ..Default::default() })
        }
        fn upload(&self, _host: &str, _name: &str, bytes: &[u8]) -> Result<Raw, String> {
            let sha = sha256(bytes);
            let mut sent = self.sent.lock().unwrap();
            let again = sent.contains(&sha);
            sent.push(sha);
            if again {
                return Ok(Raw { stage: "upload".into(), status: Some(400), detail: Some("Your replay is not faster than your current record.".into()), ..Default::default() });
            }
            Ok(Raw { stage: "upload".into(), status: Some(200), ok: true, track_id: Some(1), track_name: Some("T".into()), ..Default::default() })
        }
    }

    /// The exchange stores the upload, then the launcher is killed before step() writes anything (Task Manager,
    /// in the moment between TMX's answer and the save).
    struct KilledAfterTmxTookIt<'a>(&'a MemExchange);
    impl Uploader for KilledAfterTmxTookIt<'_> {
        fn check(&self, h: &str) -> Result<Raw, String> {
            self.0.check(h)
        }
        fn upload(&self, h: &str, n: &str, b: &[u8]) -> Result<Raw, String> {
            let _ = self.0.upload(h, n, b);
            panic!("launcher killed right after TMX took the replay");
        }
    }

    /// How the in-game TMX Upload module (horizon-host plugins/tmx-upload/tmx_upload.cpp, askHorizon) asks and reads
    /// the answer: the same request bytes, all whitespace dropped, its exchange searched in the "sites" list.
    /// None: nothing answers like TM Horizon (the module then keeps its old behaviour).
    fn module_reads_switch(port: u16, exchange: &str) -> Option<bool> {
        let mut s = TcpStream::connect(("127.0.0.1", port)).ok()?;
        s.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
        let req = format!("GET /v1/uploader HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUser-Agent: horizon-tmx-upload\r\nConnection: close\r\n\r\n");
        s.write_all(req.as_bytes()).ok()?;
        let mut answer = vec![];
        let _ = s.read_to_end(&mut answer);
        let c: String = String::from_utf8_lossy(&answer).chars().filter(|ch| !matches!(ch, ' ' | '\t' | '\r' | '\n')).collect();
        if !c.starts_with("HTTP/1.1200") || !c.contains("\"app\":\"tm-horizon\"") {
            return None;
        }
        let Some(at) = c.find("\"sites\":[") else { return Some(false) };
        let end = at + c[at..].find(']')?;
        Some(c[at..end].contains(&format!("\"{exchange}\"")))
    }

    #[test]
    fn e5_a_switch_off_is_in_the_next_answer_and_nothing_of_that_game_goes_up() {
        let t = tempfile::tempdir().unwrap();
        let s = Arc::new(Service::new(t.path()));
        let (inst, dirs) = legacy_setup(&s, "tm-original");
        set_enabled(&s, "tm-sunrise", true, true).unwrap();
        // The real endpoint on a free port (the running TM Horizon holds 27321).
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let s2 = s.clone();
        let _h = Handover::start(&[port], Arc::new(move || handover_of(&s2.inner.lock().unwrap().cfg))).unwrap();
        assert_eq!(module_reads_switch(port, "original.tm-exchange.com"), Some(true));
        assert_eq!(module_reads_switch(port, "sunrise.tm-exchange.com"), Some(true));
        assert_eq!(module_reads_switch(port, "nations.tm-exchange.com"), Some(false), "ESWC never switched on");
        // Original running, switched off in the launcher (the module sends site code "tmo").
        let mj = ModJob { id: "1-abc".into(), site: "tmo".into(), map_name: "E5".into(), file_name: "E5.Replay.Gbx".into(), time_ms: 31_000, verified: true, ..Default::default() };
        assert!(take_mod_job(&s, 27311, mj.clone(), Ok(run("UE5", 31_000))).is_none(), "on: the module's replay is queued");
        set_enabled(&s, "tm-original", false, false).unwrap();
        let t0 = std::time::Instant::now();
        assert_eq!(module_reads_switch(port, "original.tm-exchange.com"), Some(false), "the very next look says off");
        assert!(t0.elapsed() < Duration::from_secs(1), "the launcher adds no delay; the module's 5 s poll is the only one");
        assert_eq!(module_reads_switch(port, "sunrise.tm-exchange.com"), Some(true), "only that game");
        // A finish after the switch-off: the module's offer (it may not have looked yet), the autosave in the folder,
        // the host log line: nothing is queued, nothing goes up.
        std::fs::write(dirs[0].join("E5b.Replay.Gbx"), run("UE5B", 32_000)).unwrap();
        let logs = inst.path().join("horizon").join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("host.log"), format!("event: replay saved by eswc-autosave: {}\n", dirs[0].join("E5b.Replay.Gbx").display())).unwrap();
        let tell = take_mod_job(&s, 27311, mj, Ok(run("UE5", 31_000))).expect("the module hears why");
        assert!(!tell.2 && tell.3.contains("off in TM Horizon"), "{tell:?}");
        let mj2 = ModJob { id: "2-abc".into(), site: "tmo".into(), map_name: "E5b".into(), file_name: "E5b.Replay.Gbx".into(), time_ms: 32_000, verified: true, ..Default::default() };
        assert!(take_mod_job(&s, 27311, mj2, Ok(run("UE5B", 32_000))).is_some_and(|t| t.3.contains("off in TM Horizon")));
        assert_eq!(s.scan_legacy(now_ms() + 5_000), 0);
        let ex = MemExchange::default();
        run_until_idle(&s, &ex);
        assert_eq!(ex.total(), 0, "nothing of a switched-off game goes up");
        // Every switch off: the endpoint still answers (off), it does not go silent (silent = "unknown" in the module).
        set_enabled(&s, "tm-sunrise", false, false).unwrap();
        assert_eq!(module_reads_switch(port, "sunrise.tm-exchange.com"), Some(false));
    }

    #[test]
    fn e6_a_kill_between_tmx_and_the_save_sends_only_the_replay_in_flight_once_more() {
        let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let s = Service::with_dirs(cfg.path(), data.path());
        let (inst, dirs) = legacy_setup(&s, "tm-original");
        let runs: Vec<Vec<u8>> = (0..3).map(|n| run(&format!("K{n}"), 20_000 + n)).collect();
        for (n, b) in runs.iter().enumerate() {
            put_aged(&dirs[0].join(format!("K{n}.Replay.Gbx")), b, 10_000);
        }
        assert_eq!(s.scan_legacy(now_ms()), 3);
        let ex = MemExchange::default();
        // The first upload: TMX stores it, the process dies before anything is written.
        let killed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| step(&s, &KilledAfterTmxTookIt(&ex))));
        assert!(killed.is_err());
        assert_eq!(ex.total(), 1);
        let first = s.inner.lock().unwrap().queue.jobs.iter().find(|j| j.state == "uploading").map(|j| j.sha.clone()).unwrap();
        // Restart: the saved queue still holds that job (nothing marked it handled), so it goes once more.
        let s = restart(s, cfg.path(), data.path(), &[("tm-original", inst.path())]);
        assert_eq!(s.scan_legacy(now_ms()), 0, "the folder adds nothing: all three are in the saved queue");
        run_until_idle(&s, &ex);
        for b in &runs {
            let n = ex.sends_of(b);
            if sha256(b) == first {
                assert_eq!(n, 2, "the replay in flight at the kill is sent a second time");
            } else {
                assert_eq!(n, 1, "the others once");
            }
        }
        let hist = s.status().history;
        // TMX took K0 before the kill, so the launcher's history has its refused second copy, not an "ok".
        assert_eq!(hist.iter().filter(|h| h.result == "ok").count(), 2);
        assert_eq!(hist.iter().filter(|h| h.result == "refused" && h.detail.contains("not faster")).count(), 1, "TMX refuses the second copy");
        // Nothing after that: a second kill and restart sends nothing.
        let s = restart(s, cfg.path(), data.path(), &[("tm-original", inst.path())]);
        assert_eq!(s.scan_legacy(now_ms()), 0);
        run_until_idle(&s, &ex);
        assert_eq!(ex.total(), 4);

        // The save itself belongs to the window until tmx-upload.json is renamed into place: a kill after the old file
        // became .bak and before the new one is there leaves the copy from before the upload (and the old queue file).
        let bytes = run("K9", 29_000);
        put_aged(&dirs[1].join("K9.Replay.Gbx"), &bytes, 1_000);
        std::thread::sleep(Duration::from_millis(1_200));
        assert_eq!(s.scan_legacy(now_ms()), 1);
        let queue_before = std::fs::read(&s.queue_path).unwrap();
        run_until_idle(&s, &ex);
        assert_eq!(ex.sends_of(&bytes), 1);
        std::fs::remove_file(&s.cfg_path).unwrap();
        std::fs::write(&s.queue_path, &queue_before).unwrap();
        // (the queue save that removed the replay copy from the cache comes after the config save: still there)
        std::fs::write(s.cache_dir.join(format!("{}.Replay.Gbx", sha256(&bytes))), &bytes).unwrap();
        let s = restart(s, cfg.path(), data.path(), &[("tm-original", inst.path())]);
        run_until_idle(&s, &ex);
        assert_eq!(ex.sends_of(&bytes), 2, "one save behind: sent once more, refused by TMX");

        // A kill after the save (the mod's /v1/result not sent yet): its re-offer is answered, nothing is sent.
        set_enabled(&s, "tmnf", true, true).unwrap();
        let mb = run("KM", 33_000);
        let mj = ModJob { id: "m1".into(), site: "tmnf".into(), map_name: "KM".into(), file_name: "KM.Replay.Gbx".into(), time_ms: 33_000, verified: true, ..Default::default() };
        assert!(take_mod_job(&s, 27311, mj.clone(), Ok(mb.clone())).is_none());
        let (did, tell) = step(&s, &ex);
        assert!(did && tell.is_some());
        let s = restart(s, cfg.path(), data.path(), &[("tm-original", inst.path())]);
        let again = take_mod_job(&s, 27311, mj, Ok(mb.clone())).expect("answered at once");
        assert_eq!(again.3, "TM Horizon already has this replay");
        run_until_idle(&s, &ex);
        assert_eq!(ex.sends_of(&mb), 1);
    }

    #[test]
    fn e7_an_upload_notice_reaches_only_the_game_the_replay_came_from() {
        use crate::clientbridge as cb;
        struct Offline;
        impl cb::Tmx for Offline {
            fn get_json(&self, _url: &str) -> Result<serde_json::Value, String> {
                Err("offline".into())
            }
            fn get_bytes(&self, _url: &str, _max: u64) -> Result<Vec<u8>, String> {
                Err("offline".into())
            }
        }
        let b = Arc::new(cb::Bridge::new(None, Box::new(Offline), "test"));
        cb::set_global(b.clone());
        let ask = |method: &str, target: &str, key: &str, body: &str| {
            let raw = format!("{method} {target} HTTP/1.1\r\nHost: 127.0.0.1:27331\r\nX-Horizon-Key: {key}\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            serde_json::from_slice::<serde_json::Value>(&b.answer(&cb::parse_request(raw.as_bytes()).unwrap()).body).unwrap()
        };
        // Each running game's host pairs with its site code (horizon-host src/host/bridge.cpp: siteCode of the game
        // bit; TMLoader's TmForever counts as "tmnf", United's own exe as "tmuf").
        let games = ["tmn", "tms", "tmo", "tmnf", "tmuf"];
        let mut keys = vec![];
        for (n, g) in games.iter().enumerate() {
            let body = format!(r#"{{"client":"horizon-host","game":"{g}","gameName":"{g}","instance":"e7e7e7e7e7e7e70{n}"}}"#);
            ask("POST", "/v1/client/pair", "", &body);
            assert!(b.answer_ask(&format!("e7e7e7e7e7e7e70{n}"), true));
            let key = ask("POST", "/v1/client/pair", "", &body)["key"].as_str().unwrap().to_string();
            let last = ask("GET", "/v1/client/events", &key, "")["last"].as_u64().unwrap();
            keys.push((key, last));
        }
        // What each game is shown of this test's uploads (other tests may notify too: only the E7 maps count).
        let mut seen = |n: usize| -> Vec<String> {
            let (key, last) = keys[n].clone();
            let v = ask("GET", &format!("/v1/client/events?since={last}&wait=0"), &key, "");
            keys[n].1 = v["last"].as_u64().unwrap();
            v["events"].as_array().unwrap().iter().filter(|e| e["kind"] == "upload").map(|e| e["text"].as_str().unwrap().to_string()).filter(|t| t.starts_with("E7-")).collect()
        };
        let (_t, s) = svc();
        for g in ["tm-sunrise", "tmn-eswc", "tmuf"] {
            set_enabled(&s, g, true, true).unwrap();
        }
        let up = SiteUploader { has_track: vec!["sunrise.tm-exchange.com", "tmuf.exchange"], asked: Mutex::new(vec![]) };
        let mut expect = |game: &str, site: &str, map: &str, uid: &str, shown_in: &[&str]| {
            {
                let mut i = s.inner.lock().unwrap();
                admit(&mut i, make_job(game, site, "x.Replay.Gbx", map.into(), None, "folder", run(uid, 40_000), ModRef::None), false, 0).unwrap();
            }
            run_until_idle(&s, &up);
            for (n, g) in games.iter().enumerate() {
                let got = seen(n);
                if shown_in.contains(g) {
                    assert_eq!(got.len(), 1, "{map} once in {g}: {got:?}");
                    assert!(got[0].starts_with(map));
                } else {
                    assert!(got.is_empty(), "{map} must not show in {g}: {got:?}");
                }
            }
        };
        expect("tm-sunrise", "sunrise.tm-exchange.com", "E7-Sunrise", "U71", &["tms"]);
        // "Upload failed" (TMX refused it) too, only in ESWC
        expect("tmn-eswc", "nations.tm-exchange.com", "E7-ESWC", "U72", &["tmn"]);
        // Forever: TMNF and TMUF share the replay folder, the job's game names the exchange, not the exe that drove
        // it: both Forever games, none of the others.
        expect("tmuf", "tmuf.exchange", "E7-Forever", "U73", &["tmnf", "tmuf"]);
        // A skipped replay (switched off) shows nowhere.
        {
            let mut i = s.inner.lock().unwrap();
            admit(&mut i, make_job("tm-sunrise", "sunrise.tm-exchange.com", "x.Replay.Gbx", "E7-Off".into(), None, "folder", run("U74", 40_000), ModRef::None), false, 0).unwrap();
            i.cfg.games.get_mut("tm-sunrise").unwrap().enabled = false;
        }
        run_until_idle(&s, &up);
        for n in 0..games.len() {
            assert!(seen(n).is_empty());
        }
    }

    // ------------------------------------------------------------ switched off in the game (0.5.8)

    #[test]
    fn the_game_switches_its_own_game_off_and_only_its_own_offs_back_on() {
        let (_t, s) = svc();
        let (_inst, dirs) = legacy_setup(&s, "tm-original");
        set_enabled(&s, "tm-original", true, true).unwrap();
        set_enabled(&s, "tm-sunrise", true, true).unwrap();
        std::fs::write(dirs[0].join("G.Replay.Gbx"), run("UG", 11_000)).unwrap();
        assert_eq!(s.scan_legacy(now_ms() + 5_000), 1);
        // Off from Original's module: that switch only, its waiting job goes like at the player's switch-off.
        let r = switch_from_game(&s, "tmo", false).unwrap();
        assert_eq!(r, GameSwitch { changed: vec!["tm-original".into()], uploading: false });
        {
            let i = s.inner.lock().unwrap();
            assert!(i.queue.jobs.is_empty());
            assert_eq!(i.cfg.history[0].detail, SWITCHED_OFF);
        }
        let st = s.status();
        let view = |g: &str| st.games.iter().find(|v| v.game == g).cloned().unwrap();
        assert!(!view("tm-original").enabled && view("tm-original").off_by_game, "shown as off in the game");
        assert!(view("tm-sunrise").enabled && !view("tm-sunrise").off_by_game);
        let saved = load_config(&s.cfg_path);
        assert!(!saved.enabled("tm-original") && saved.games["tm-original"].off_by_game, "saved at once");
        let v: serde_json::Value = serde_json::from_str(&handover_of(&saved)).unwrap();
        assert_eq!(v["sites"], serde_json::json!(["sunrise.tm-exchange.com"]), "the module's next look says off");
        assert_eq!(v["gameSwitch"], GAME_SWITCH_API);
        // Off again: nothing to do. On again from the game: back on, only replays from now on count.
        assert_eq!(switch_from_game(&s, "tmo", false).unwrap(), GameSwitch { changed: vec![], uploading: false });
        let before = now_ms();
        assert_eq!(switch_from_game(&s, "tmo", true).unwrap(), GameSwitch { changed: vec!["tm-original".into()], uploading: true });
        let c = load_config(&s.cfg_path);
        assert!(c.enabled("tm-original") && !c.games["tm-original"].off_by_game && c.games["tm-original"].since >= before);
        // Switched off by the player in TM Horizon: the game cannot turn it on.
        set_enabled(&s, "tm-original", false, false).unwrap();
        assert_eq!(switch_from_game(&s, "tmo", true).unwrap(), GameSwitch { changed: vec![], uploading: false });
        // Off from the game, then the player switches it in TM Horizon: the mark is gone, the player decided.
        set_enabled(&s, "tm-original", true, false).unwrap();
        switch_from_game(&s, "tmo", false).unwrap();
        set_enabled(&s, "tm-original", true, false).unwrap();
        set_enabled(&s, "tm-original", false, false).unwrap();
        assert!(!s.status().games.iter().any(|g| g.off_by_game));
        assert_eq!(switch_from_game(&s, "tmo", true).unwrap().changed, Vec::<String>::new());
        // Never switched on: the game turns nothing on (no first-enable question skipped), unknown codes are refused.
        assert_eq!(switch_from_game(&s, "tmn", true).unwrap(), GameSwitch { changed: vec![], uploading: false });
        assert!(!s.status().games.iter().any(|g| g.game == "tmn-eswc" && g.enabled));
        assert!(switch_from_game(&s, "tm2020", false).is_err());
        assert!(switch_from_game(&s, "", true).is_err());
    }

    #[test]
    fn tmuf_off_in_the_game_also_stops_its_stadium_runs() {
        let (_t, s) = svc();
        set_enabled(&s, "tmnf", true, true).unwrap();
        set_enabled(&s, "tmuf", true, true).unwrap();
        // TMNF's module: TMNF only (with TMNF switched off no Stadium replay goes anywhere).
        assert_eq!(switch_from_game(&s, "tmnf", false).unwrap().changed, vec!["tmnf".to_string()]);
        assert!(s.inner.lock().unwrap().cfg.enabled("tmuf"));
        assert_eq!(switch_from_game(&s, "tmnf", true).unwrap().changed, vec!["tmnf".to_string()]);
        // TMUF's module: both, else its Stadium runs would still go to tmnf.exchange.
        let r = switch_from_game(&s, "tmuf", false).unwrap();
        assert_eq!(r, GameSwitch { changed: vec!["tmuf".into(), "tmnf".into()], uploading: false });
        assert_eq!(switch_from_game(&s, "tmuf", true).unwrap().changed, vec!["tmuf".to_string(), "tmnf".to_string()]);
        // A TMUF-only player: TMNF is left as it was (never on stays never on, so TMUF's Stadium fallback keeps working
        // when TMUF is switched on again).
        let (_t2, s2) = svc();
        set_enabled(&s2, "tmuf", true, true).unwrap();
        assert_eq!(switch_from_game(&s2, "tmuf", false).unwrap().changed, vec!["tmuf".to_string()]);
        let c = s2.inner.lock().unwrap().cfg.clone();
        assert!(!c.games.contains_key("tmnf") && !c.switched_off("tmnf"));
    }

    #[test]
    fn a_config_from_before_the_game_switch_still_loads() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("tmx-upload.json");
        std::fs::write(&p, r#"{"confirmed":true,"games":{"tmnf":{"enabled":true,"since":5,"scanned":7}},"modKey":"","history":[],"done":[],"logins":[]}"#).unwrap();
        let c = load_config(&p);
        assert!(c.enabled("tmnf") && !c.games["tmnf"].off_by_game && c.games["tmnf"].scanned == 7);
        // and the new field is written in camelCase (older launchers ignore it)
        save_config(&p, &c).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"offByGame\": false"));
    }
}
