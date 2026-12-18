# TMX replay auto-upload

Off by default. Settings → "TMX replay upload": one switch per game ("Upload new personal bests to TMX"),
a confirm dialog on the first switch-on, "Upload replay…" for a single file, the queue and a plain history
(map, time, site, result, link). Code: `apps/launcher/src-tauri/src/tmxupload.rs`, UI `src/ui/TmxUpload.tsx`.

## Flow

```
100% TMX mod (127.0.0.1:27311-27315)  ─┐
replay folder / Horizon Host log       ─┼─> queue ─> hidden webview on https://<exchange>/replayupload
"Upload replay…"                        ─┘            (EmbeddedWeb profile) ─> GET /replayupload (token)
                                                                            ─> POST /api/replays/upload
```

1. **Sources**
   - **TMNF / TMUF: the 100% TMX mod's bridge.** Same protocol as the browser extension (bridge.js):
     `GET /v1/ping`, `POST /v1/pair` (the mod shows "A browser wants to connect – Allow / No"; F9), then
     `GET /v1/next?wait=25` with `X-TMX-Key`, `GET /v1/file?id=`, `POST /v1/result`. The result goes back to the
     mod so its overlay says what happened. Jobs the mod could not match to the map (`verified:false`), jobs
     for a game whose switch is off and unknown sites are answered with a reason and not uploaded.
   - **TMNF / TMUF without the mod: the Forever replay folder** (`Documents\TrackMania\Tracks\Replays\Autosaves`
     and the top level of `...\Replays`; `Downloaded` is never read), same switch, same queue. Which files are
     "mine" (`tmxfolder.rs`):
     1. `Autosaves\` holds what the game itself saves for the active profile (`<profile>_<map>.Replay.gbx`,
        one file per profile and map, overwritten by the next best). These count as the player's own; their
        driver login (read from the replay header, chunk 0x03093000 via `gbx::replay_head`) is remembered
        as one of "my logins" (`logins` in `tmx-upload.json`, at most 8).
     2. Replays in the top level of `Replays\` (saved by hand, ghosts saved from a leaderboard, files copied
        in from others) count only when their driver login is one of "my logins"; otherwise they are skipped
        with "Not your replay (driver ...)" in the history. No header or no login: skipped.
     3. Only files written after the switch was turned on and after the folder watermark (below), at least 2 s old.
     4. Exchange: environment other than Stadium goes to tmuf.exchange; Stadium goes to tmnf.exchange when that
        switch is on, else tmuf.exchange (TMNF and TMUF share the folder). A Stadium map that exists only on
        tmuf.exchange is refused with TMX's normal answer. When the player switched TMNF *off* (not just never
        on), Stadium replays are not uploaded at all, and a TMUF replay refused with "Could not find a track" gets
        no second try on tmnf.exchange: "TMNF off" must not send TMNF runs to TMX another way. A TMUF-only player
        (TMNF never switched on) keeps both.
     5. Duplicates: a replay offered by the mod and found in the folder uploads once. The queue and the
        handled list compare the SHA-256 and also the run (map uid + time from the header), so a re-written
        copy of the same run counts as the same.
   - **ESWC / Sunrise / Original: new replay files.** `<game>\GameData\Tracks\Replays` and `…\Replays\Autosaves`
     (where Horizon Host's ESWC Autosave plugin and the old ESWC Autosave save), plus the host's
     `REPLAY_SAVED` events from its newest log (`<game>\horizon\logs\*.log`, line
     `event: replay saved by <source>: <path>`). Only files written after the switch was turned on, at least
     2 s old (finished writing). `validable="0"` in the header is no reason to skip: every Original, Sunrise and
     ESWC autosave carries it, also for plain solo runs, and TMX accepts them (checked against 98 autosaves of an
     Original player, 33 of which TMX took when uploaded by hand). TMX decides, its refusal text lands in the
     history. The autosave file and the "… TMX.Replay.Gbx" or "Map(00'20''90)" copy of one run are the same run
     (map uid and time) and upload once. A replay that cannot be read when it is found is tried again for two
     minutes, then noted in the history.
   - **"Upload replay…"**: any .Replay.Gbx, sent to the chosen game's exchange.
  - **Validation runs are skipped** (automatic sources, tmnf/tmuf.exchange): the replay carries no validation
    flag, so a run whose driver login is the map's author login is looked up first
    (`/api/tracks?uid=<map uid>`). Only when TMX does not know the map it is skipped ("Run on your own map,
    which is not on TMX"). Own maps that are on TMX, other people's maps and a failed lookup upload as
    usual. "Upload replay…" never looks up.
2. **Queue rules**: one upload at a time, at least 2 s between uploads, the same replay (SHA-256) never
   twice (a list of handled replays is kept). Transient errors (network, timeout, 429, 5xx) are retried
   after 10 s, 30 s, 2 min, 5 min, 15 min, then the job fails. TMX's refusals (e.g. "not faster than your
   record", wrong track) are final. Not signed in: the job waits, the UI shows "Sign in to <site>" and the
   job is tried again every 90 s or right after a successful check.
3. **Upload**: a hidden child webview with the label `tmxupload` on the embedded browser's WebView2 profile
   (`<local app data>\EmbeddedWeb`, same environment options as the visible one) loads
   `https://<exchange>/replayupload`. A script then does exactly what bridge.js does: fetch `/replayupload`
   for the `data-antiforgery` token, POST the file as `file` with `__RequestVerificationToken` to
   `/api/replays/upload`. It reports back by navigating to `tmhub-upload:<nonce>#<json>` (caught and
   cancelled by the webview's navigation handler) with only: stage, HTTP status, "has token", track id/name and
   TMX's error text. Link in the history: `https://<exchange>/trackshow/<id>`.
4. **Signed out**: TMX answers `/replayupload` with **401** but the page still carries an antiforgery token,
   so "no token" alone is not the sign-in test; 401/403 is.

## What counts as new, also after a crash or a power loss

There is no save at exit: a reboot or an empty battery would skip it. Everything is written when it changes:

- `tmx-upload.json` on every change (switch, history, handled list, folder watermark): the previous file is renamed to
  `tmx-upload.json.bak`, the new one is written to a temporary file, flushed to disk and renamed into place. At start the
  file is read; when it is damaged or missing, the `.bak` (one save behind) is used. When both are damaged, every switch
  starts **off** with a line in the history ("The upload settings could not be read ..."), the broken file is kept as
  `tmx-upload.json.damaged`, saved jobs are dropped. Turning a game on again counts only replays from then on. A damaged
  file never turns into "every replay is new".
- **Folder watermark** `games.<game>.scanned`: after each pass over a game's replay folders (and the host log), every file
  written up to 2 s before the pass has been handled (queued, uploaded or skipped). Only files written after
  `max(switch-on time, watermark)` are looked at, also after a restart. Until 0.5.6 the only memory of "looked at" was in
  RAM, so every start re-read every replay since the switch-on (TMX lookups for own-map runs, "Not your replay" lines again)
  and anything not in the handled list (skipped, unreadable, dropped from the queue, the job of an upload that was cut
  off) went out again. A file that cannot be read yet holds the watermark below its time until its two-minute retry ends.
  Replays written while TM Horizon was not running are new: they go up at the next start.
- **Handled list** (`done`, SHA-256 and "run:<uid>:<time>"): checked when a replay is queued and again right before it is
  uploaded, so a saved job whose upload went through just before a crash (history written, queue file not) is dropped.
- Replay copies in `cache\` are flushed to disk before `queue.json` names them.

## Off means off

One switch per game (Settings > TMX upload; the setup wizard only turns games on). Switching a game off:

- drops its waiting jobs at once (a "skipped: Auto-upload turned off" line each). Dropped, not held: a held job would go up
  at the next switch-on, maybe days later; only an upload already on its way finishes. A job of the mod's bridge is
  answered "off in TM Horizon" when the mod offers it again, so its queue moves on.
- Automatic sources (folder, host log, the mod's bridge) queue nothing for it; the check runs again under the lock, so a
  switch-off during a scan or a TMX lookup wins. The upload step checks the switch once more before anything goes out, and
  saved jobs of a game that is off at the next start are dropped. "Upload replay..." by hand is one explicit upload and
  works without the switch.
- The in-game TMX Upload module (Horizon Client 0.4.3) reads the switch from the handover endpoint below and shows
  "Uploader: off in TM Horizon"; it queues nothing then and offers TM Horizon nothing.
- **Switching the TMX Upload module off in the game switches TM Horizon's upload for that game off too** (0.5.8 with
  TMX Upload 0.1.3, owner's decision 2026-12-17 after the tester report "toggled off, the feature is still on": before, the
  module's switch only stopped the module and TM Horizon kept uploading the game's replays from the folder). See "Switched off
  in the game" below.
- The 100% TMX mod keeps its own switch and queue (its "Uploading your replay through the browser..." note comes from the
  mod); TM Horizon answers its jobs for a game that is off with "Auto-upload to <site> is off in TM Horizon".

### Switched off in the game

The module tells TM Horizon over the Horizon Client's **client bridge** (`clientbridge.rs`, 127.0.0.1:27331-27335): the host
already holds a pairing key for it (`X-Horizon-Key`, 64 hex from the OS random source, handed out only after the player
pressed Allow in TM Horizon). No new port, no new key, no new way in.

```
module switched off -> host bridge_request -> POST /v1/upload/switch {"site":"tmuf","on":false} + X-Horizon-Key
                    <- {"ok":true,"changed":["tmuf","tmnf"],"uploading":false}
```

- **Who may send it**: only a paired game (401 without its key), only for its own game: the `site` must be the game the key
  was paired for (TMNF and TMUF count as one, TMLoader's TmForever.exe pairs as `tmnf` in TMUF too), else 403. Host must be
  127.0.0.1/localhost (DNS rebinding), and a request with an `Origin` header is refused (403): browsers send Origin with every
  POST, the host never does. A page cannot add `X-Horizon-Key` without a CORS preflight, which TM Horizon never allows (no CORS
  headers). POST only; GET has no effect (404). The key's rate limit applies.
- **What it may change**: only the TMX upload switches of that game, nothing else (`tmxupload::switch_from_game`):
  - `on:false`: every switch of the game that is on goes off, exactly like the player's own switch-off (waiting jobs dropped
    with a line), and the game is marked `offByGame` in `tmx-upload.json`. Settings shows "Off in the game" under the switch.
    TMUF switches TMNF off too while it is on: both share the replay folder and a Stadium run goes to tmnf.exchange while TMNF
    is on, so TMUF off alone would still upload TMUF's Stadium runs. A TMNF that was never on stays untouched (never on is not
    "switched off", the TMUF-only rule above keeps working). TMNF alone is enough for TMNF.
  - `on:true` (the module switched on again, or the next start with the module on after it switched TM Horizon off): only
    switches the game itself turned off come back on (`offByGame`), and only when the first-enable question was answered
    once (`confirmed`). A switch the player turned off in TM Horizon, or one never turned on, stays off: the game cannot
    switch uploading on by itself. Any switch in TM Horizon's settings clears `offByGame` (the player decided last). Back on,
    only replays written from then on count, as with any switch-on.
  - Why this rule for "on": "off means off" must not become "the game turns uploads on behind my back". Undoing its own
    switch-off is what the player expects from the module's switch; anything more (turning on a game the player switched
    off in TM Horizon, or never agreed to) would need the confirm dialog, which only TM Horizon shows. The module then shows
    "Turn it on in TM Horizon" as before.
- **Which TM Horizon understands it**: the handover answer has `"gameSwitch": 1` from 0.5.8. The module only sends to such a
  TM Horizon; with an older one (0.5.7) it keeps the old note ("TM Horizon still uploads this game's new replays. Turn that
  off in TM Horizon"). An older module (Horizon Client 0.4.3) never sends it; TM Horizon 0.5.8 works with it as 0.5.7 did.
- **Did it arrive**: while the module is off the host drops the answers to its bridge requests, so the module watches the
  handover answer instead (every 5 s): once its game is no longer listed it shows "Off in TM Horizon too.". Not paired or
  TM Horizon not running: nothing is sent, it goes out once TM Horizon answers while the game still runs (at most three sends,
  10 s apart). Switched off while TM Horizon was closed and the game closed before TM Horizon started: TM Horizon's switch
  stays on (the module is not loaded at the next start, so it cannot send anything then).

## Queue survives a restart

`<local app data>\tmx-upload\queue.json` (job metadata: game, map, time, state, attempts, next try, the mod's
job id) and `cache\<sha256>.Replay.Gbx` (a copy of every waiting replay, so jobs the mod handed over through
its bridge, which exist only in memory, can continue without the mod). Written whenever the queue changes. At
start the jobs come back: an interrupted upload waits again, a retry keeps its attempts and time, a mod job is
not taken a second time when the mod re-offers it, and the mod hears the result once the job is done. Limits:
100 jobs, 256 MB of replays, 7 days; what falls out (also a missing or changed cache file) is dropped with a
"skipped" line in the history. Finished jobs delete their copy.

## Handover with the browser extension (TMX Universal Track Downloader)

TM Horizon serves `GET /v1/uploader` on the first free port of
127.0.0.1:27321–27325:

```json
{ "app": "tm-horizon", "version": "0.3.0-beta.1", "uploading": true,
  "sites": ["tmnf.exchange"], "last": { "at": 0, "map": "A01", "site": "tmnf.exchange", "ok": true,
  "result": "ok", "detail": "Uploaded to A01-Race", "link": "https://tmnf.exchange/trackshow/1" } }
```

Loopback only, `Host` must be 127.0.0.1/localhost (a DNS-rebound page carries its own domain), no CORS
header. From 0.5.7 the port stays open while TM Horizon runs, with every switch off it answers `"uploading": false`,
`"sites": []` and no `last` (the in-game TMX Upload module reads its game's switch from `sites`). The extension treats
`uploading: false` like no answer. `"gameSwitch": 1` (0.5.8): this TM Horizon takes the game's switch-off over the client
bridge (above). Screenshot/test builds with `TMHUB_NO_BRIDGE=1` open no port. The extension's bridge probes these ports before it
talks to the mod: when TM Horizon answers `uploading:true` it does not pull jobs from the mod, and its
/replayupload card says "Connected via TM Horizon". Without TM Horizon it works standalone as before. So
exactly one of them pulls jobs and nothing is uploaded twice.

## Competition Patch 2.0

TMX requires Competition Patch 2.0 for TMNF/TMUF replays from 2026-11-19. CP 2.0 stores a server-signed,
encrypted block inside the replay, and TMX checks it on upload (donadigo.com/tmcp: "The input and
signature validation is performed on TMX when the replay is uploaded"). The format is not documented, so
TM Horizon **cannot tell from the file** whether a run was driven with CP 2.0 and does not skip anything for
it; the UI says so, and TMX's refusal text lands in the history. A safe pre-check would need donadigo to
document a marker.

## Privacy

- No passwords, cookies or tokens leave WebView2. Rust never reads cookies; the antiforgery token is read
  and used only by the script inside the exchange page and is not sent back.
- The replay file itself goes only to the exchange the game belongs to (https, its own origin).
- Stored in `<config>\tmx-upload.json`: the switches, the mod's pairing key (a loopback secret the mod hands
  out after Allow, like the extension keeps it), the history (last 100) and SHA-256 hashes of handled
  replays. Nothing goes to any TM Horizon server.

## Tests

`cargo test tmx` (tmxupload, tmxfolder, tmxqueue): queue (gap, one at a time, backoff, sign-in wait, dedupe), answer classification,
replay header, folder scan and host-log parsing, the handover endpoint (rebinding refused, open with every switch off),
a fake mod bridge (pairing with Allow, 401 re-pair, jobs, results) and a fake exchange (401 signed out,
503 then success, "not faster" refusal). Crash and switch-off tests (0.5.7): a restart after a kill uploads and notes
nothing again (watermark and handled list each enough alone), a crash between history and queue file, a half-written and
a zeroed config with and without a good `.bak`, every switch-off path (waiting jobs, mod job, folder/host/mod sources, a
job that slipped in, saved jobs at start, TMNF off with TMUF on), the handover with every switch off. Switched off in the
game (0.5.8): `switch_from_game` (off with waiting job dropped, on only for its own off, a player's switch clears the mark,
TMUF with and without TMNF, unknown codes, an old config file) and `POST /v1/upload/switch` on the client bridge (no or wrong
key, rebound Host, GET, Origin, another game, bad body, not wired, a forgotten pairing). No test talks to a real exchange.
