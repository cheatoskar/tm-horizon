# Changelog

## 0.5.10 "Launcher Preview" (2026-12-25)

Release text: `docs/release/notes-0.5.10.md`.

- The Horizon Client updates by itself in ESWC, Sunrise and Original too (Settings, "Auto-update mods", on by default). Until now
  that was only so for TMNF and TMUF; the older games just showed "Update available". Not while the game runs, and not when another mod's
  loader would have to move.
- Nations ESWC, Sunrise and Original: **4 GB of memory** (game page, Performance). Sets the large address flag of the game's exe, so
  Windows gives the 32-bit game 4 GB of address space instead of 2. Against black textures and crashes when the game runs out (a report from
  Original, most likely that). Off by default; off again gives back the identical file. Needs Horizon Client 0.4.6 when the client is
  installed. Tried in Original, not yet in ESWC and Sunrise. Not proven that it cures the black textures.
- Editor Tools, the Horizon Client's new plugin for the track editor, belongs to the client's own modules: it comes with the client's update and is off
  until switched on.
- Website: the download page names the AppImage as it is called on the release page, without the .deb and .rpm that do not exist.

## 0.5.9 "Launcher Preview" (2026-12-24)

Release text: `docs/release/notes-0.5.9.md`.

- OpenTMF in the library (my open-source rewrite of TMNF, own family `opentmf`): Get downloads the latest GitHub release into
  `%LOCALAPPDATA%\Programs\OpenTMF` (GitHub's digest and the release's `SHA256SUMS.txt` must agree), Play starts its launcher,
  the page has Folder and Remove (recycle bin, only the copy installed from here). Found through OpenTMF's own `install.json`,
  so copies installed elsewhere show up too. OpenTMF keeps updating itself and its mods; TM Horizon writes no
  `.tm-horizon-managed` marker. No Linux download yet, the page says so. Play time counts the game, not its launcher.
  - Own cover (its logo), page header and logo from its icon and screenshots (`tools/make-opentmf-art.py`, `store-art/opentmf`), and a real
    description: pictures, six short points and that it does not use the Nadeo servers.
  - Its plugins with icon and version on the page, from the hub's index. Installing stays in OpenTMF's own launcher.
  - Its game modes (`addons.json` next to `OpenTMF.exe`, from the version that brings them) as cards with a switch. A switch
    changes only `[addons] added` in OpenTMF's `settings.toml`, and only while OpenTMF is closed (it writes the whole file).
- The page's size is set again after the window was resized or maximized: once it stayed small in the corner.
- The embedded browser comes back after a crash. RivaTuner's overlay (RTSSHooks64.dll, MSI Afterburner) crashed its process
  right after my start; from then on the Maps page loaded forever and uploads could not work until a restart. Both views
  notice it now (`webguard.rs`) and open anew: the Maps page at the page that was open, an upload is tried once more if
  nothing was sent yet. After three crashes within a minute the page says what happened instead.
- Library in the sidebar always opens the library. It reopened the last game page, also one opened from Home, and that page's
  "Library" button went back to Home. Maps and Skins no longer reopen a map or the skin library either.
- Horizon Client card: the launcher's own logo, real screenshots instead of pictures from the test program. The switch in the
  module list sits level with its label.
- TMX upload, tester report "it detects the TMX session but doesn't upload anything, nor do I get a notification":
  - TMX answering 401/403 to the upload itself was read as "signed out" although the upload page had just opened. The replay
    then waited for a sign-in that was already there, without a word. It is now tried again like other TMX errors.
  - Reproduced on my PC (TMO, 0.5.8): the exchange had signed me out (nations: at most 8 days after the sign-in), the upload page answered 401, the
    replay went into the queue and neither the game nor the launcher said anything. The launcher now shows it too, with Sign in.
  - The in-game module's "Not uploaded: the replay could not be matched to this map" for Original, Sunrise and ESWC was wrong:
    the same replay goes up from the replay folder. It says so now, and the extra "skipped" line in the history is gone.
  - One sign-in for all exchanges: they share the ManiaExchange account, but each keeps its own session. When one answers
    "signed out", the hidden page opens its login page once; while the account is signed in that leads straight back, signed
    in, and the replay goes up. A page that asks for a password ends it (tried again after 10 min or a sign-in).
  - Smoothed copies from TMVS (`… (TMVS smooth).Replay.Gbx`) are never uploaded, not from the folder, not by hand and not from a
    queue saved by an older version. One of mine was waiting to go up as a normal run.
  - Tests: two that got in each other's way when run side by side (ping.exe count, identification cache) no longer do.
  - The first time a replay has to wait (signed out or TMX error), the game says so. Before, only the final answer showed.
  - Signed out: one look per exchange (90 s, then up to 15 min) instead of one per waiting replay every 90 s; with a few
    waiting replays that was up to 978 page loads a day here. Signing in in TM Horizon's browser sends them at once.
  - Every copy of ESWC, Original and Sunrise is watched now (all found folders and separate installations). Only the one Play
    starts was looked at, so runs in a second copy never went up and nothing said so (only one of my two TMO folders was watched).
  - A saved "looked at until" time in the future (clock ahead once) hid every new replay until then. Since 0.5.7.
  - The Competition Patch note says which tracks it is about (Nadeo, Star, Classic). Space between the game list and Upload replay.
  - New replays go before the ones that already failed once. Retries start after 5 s instead of 10 s (8 tries, was 6).
- Play right after the start also works for ESWC, Original and Sunrise from the saved scan (the lookup used the wrong names).
- Linux: mods and tools installed by the launcher keep their executable bit.

## 0.5.8 "Launcher Preview" (2026-12-18)

Windows, plus Linux experimental (AppImage built on Ubuntu 22.04, Arch package), built with
`TMHUB_RELEASE_PREVIEW=1`. Release text: `docs/release/notes-0.5.8.md`.

- Auto-update on by default: Settings > Updates has "Auto-update mods" (on, also for settings files from before). At start,
  after the fresh mod index, TMLoader mods that are switched on and not pinned in a profile and have a newer download are
  updated, then the Horizon Client in TMLoader. Skipped while TMLoader or the game runs; only successes show a note. Catalog
  mods: auto-update is on for new installs of everything TM Horizon can update itself (GitHub release with an asset pattern,
  hub projects), still off for fixed links and never for `dinput8.dll` loaders. Existing install records keep their switch.
- Horizon Client update on the Forever card: one progress line (download with MB and percent, then "Updated to x" or the error
  with Retry), no profile choice (profiles with the client on run the newest version, pinned profiles stay and are named), and
  the History records only the new version folder instead of hashing and copying every old version (about 900 MB here, the
  minutes-long part).
- Mod catalog: BlockMover (Timdz42, TMNF track editor, needs TMLoader and TMUnlimiter). Tags like `v.1.2.4` count as 1.2.4.
- TMLoader servers: TM Horizon also reads the author-run servers of Cinemania, LouisMod, Twinkie, TMFLiveReplay and ForeverRPC
  next to Always Official.
- Mods from GitHub repositories without a licence whose authors publish the release for players (`authorReleases` in
  release-policy.json; BlockMover, Shweetz's TMInterface plugins) install on the player's click from the author's release.
  The hub never mirrors them; the hub import keeps them link only.
- Sidebar Mods always opens the mod list (search and filters kept). After Back from a mod opened from Home or a game page it
  reopened that mod page.
- Play and Open map work right after the start: before the first scan they use the last saved scan (and check the folder still
  exists) instead of saying "Not installed" for up to 40 s on a busy PC.
- Recommended: Highlands is no longer offered when it is installed. Before the first scan the backend had no snapshot, so it
  never counted as done; the card now waits for the backend and asks again after a new scan.
- Installations: "Make default" stays on the default folder too, greyed, so every row has the same layout.
- Primary buttons and Play: accent outline and accent text, the accent fill on hover (my pick from four candidates). Off
  buttons get a grey edge, keyboard focus a ring.
- TMX upload: switching the TMX Upload module off in the game switches TM Horizon's upload for that game off too (tester
  report: "when disabling tmx upload (toggled off) the feature is still on"). The module's switch only stopped the module, and
  TM Horizon kept uploading the game's replays from the replay folder. Horizon Client's TMX Upload 0.1.3 now tells TM Horizon
  over the client bridge it is already paired with (`POST /v1/upload/switch`, key and loopback as before, refused with an
  `Origin` header, only for the paired game). Settings shows "Off in the game" under the switch. Switching the module on
  again turns back on only what the game turned off; a switch turned off in TM Horizon stays off. TMUF off also turns TMNF off
  while it is on (shared replay folder, Stadium runs go to TMNF-X). The handover answer says `"gameSwitch": 1`, so older
  modules and older TM Horizons keep the old behaviour. Needs the TMX Upload module from Horizon Client 0.4.4.

## 0.5.7 "Launcher Preview" (2026-12-10)

Windows, plus Linux experimental (AppImage built on Ubuntu 22.04, Arch package), built with
`TMHUB_RELEASE_PREVIEW=1`. Release text: `docs/release/notes-0.5.7.md`.

- Game page, Mods: *Update all* over the TMLoader mods of the profile that have a newer version (when two or more do), as the
  mods TM Horizon installs itself already had. One after the other; a failed one says so and the rest go on, then one
  message with how many were updated.
- TMX upload: a crash, a reboot or an empty battery no longer makes old replays new (tester report 2026-12-09: "the next
  session tries to upload every single replay file"). The settings and the handled list were already written on every change,
  but which replay files had been looked at was kept only in memory, and "new" meant "written after the switch-on": every start
  went through every replay since then again, and whatever was not on the handled list went out again (replays that had been
  skipped, unreadable or dropped from the queue, an upload cut off by the crash). A saved watermark per game now marks what was
  looked at, the handled list is checked again right before each upload, and the settings file keeps a copy of the previous save:
  a damaged file falls back to it, and when both are damaged every switch starts off instead of reset to "everything is new".
- TMX upload: off means off. Switching a game off drops its waiting uploads at once (also a job a folder scan or TMX lookup was
  adding at that moment, and saved jobs at the next start), the 100% TMX mod's job is answered "off", TMNF off no longer sends
  TMNF's Stadium replays to TMUF-X or a TMUF replay to TMNF-X as the second try, and the in-game TMX Upload module (Horizon Client
  0.4.3) shows "Uploader: off in TM Horizon" and offers nothing. For that the handover port stays open while TM Horizon runs
  (`"uploading": false` with every switch off).
- Profiles: play mode lists TMLoader profiles with TMInterface again, greyed and marked "TAS only" (they used to vanish, so a
  `default` profile that got TMInterface looked deleted). One click opens them in TAS mode; they are never picked as the play profile.
  A new profile whose name exists already (any case, "Default" vs `default.yaml`) is refused with a note and an offer to select the
  existing one, instead of silently being saved as "Default (2)".
- TMX upload: the in-game note about an upload ("Replay uploaded to TMX", "Upload failed") only shows in the game the replay
  came from. It went to every game with Horizon Client, so a TMNF auto-upload's "Upload failed" popped up in Sunrise (my test
  2026-12-07). Mod updates and server events still go to every game.
- Horizon Client: Game settings counts as part of the client package, so a client update updates it too and *Active mods* lists it.
- Home, Nations ESWC, Sunrise and Original: *Active mods* was empty (not even the "no mods" text) while Horizon Client and my
  shaders ran in the folder: the whole box was skipped for games without a mod loader, so the 0.5.6 entry for Horizon Client never
  showed. It now lists Horizon Client with its switched-on modules and proxy-DLL mods such as TM Vibrant Shaders (the `d3d9.dll`),
  or the "no mods" text. It reads the folder the game starts from, and the heading and the profile count show the same number.
- Nations ESWC in `C:\Program Files (x86)\TrackMania Nations ESWC`: a copy without StarForce there is a normal ESWC copy now
  (player report 2026-12-12: "Unsupported version with copy protection" for a game that runs). TM Horizon reads only
  `TmNationsESWC.exe` and `TmNationsESWCLauncher.exe` in that folder and compares their SHA-256 with a short list (today the
  unofficial 1.80 patch); on a match the copy is found, starts and is handled like ESWC anywhere else, otherwise nothing in the
  folder is opened, as before. Even in a matching copy only those two exes start (never StarForce's `tmn.exe`), and every
  start hashes them again and holds them until the game runs. The note for a blocked copy now says it is the StarForce version and links the Windows 10 version
  on TMN-X. My own copy in that folder is Nadeo's StarForce original (`.sforce3` sections in the exe; `tmn.exe` and `tmn.dll` are
  StarForce's driver setup and protect.dll and are the same in the patched copy), so it stays blocked. Program Files needs admin
  rights: ESWC mods, Horizon Client and a hub loader (`dinput8.dll`) say so before anything is written instead of stopping on
  "access denied"; files that can go through the UAC prompt (catalog mods without a loader, DXVK) still do.
- StarForce copies outside Program Files: a game folder anywhere whose exe has StarForce sections (`.sforce3`, read from the
  first 4 KiB of the exe) is treated like the original in Program Files: never started, no mods, no Horizon Client, no
  separate installation. An ESWC copy like that shows up with the same note and link instead of as a game. Before, only
  the Program Files folder and StarForce's `protect.dll` next to the exe were caught.
- Home: the news card could start with a blank gap above the items. The check that hides cut-off items kept its hidden state on
  items that moved when the list refreshed; it now runs after every render.
- Openplanet plugin page: same layout as the other mod pages (one title, Install with its state in the action column next to the
  openplanet.dev button, no second copy of the description or the game tag).

## 0.5.6 "Launcher Preview" (2026-12-01)

Windows, plus Linux experimental (AppImage built on Ubuntu 22.04, Arch package), built with
`TMHUB_RELEASE_PREVIEW=1`. Release text: `docs/release/notes-0.5.6.md`.

- Statistics: replays of Nations ESWC, Sunrise and Original are read again (they all counted as empty). Their
- TMX upload: a replay goes up as the game names it, "PS-Short-Desert 2(01'14''76)", not under the autosave's file name with its format codes.
  header chunks carry the old id 0x2403F000/0x2403F001 (version 4, nickname but no login), which the replay reader
  did not know; the header cache moves to `stats-headers-v5.json` so the empty entries are read again.
- Home: Active mods shows Horizon Client and its switched-on modules on ESWC, Sunrise and Original (it lives in the
  game folder there, not in a TMLoader profile, so the list stayed empty).
- Horizon Client on ESWC, Sunrise and Original: install and update put in every module plugin of the package
  (Autosave, Controller fix, WR Hunter and the others), through the same path as a single module install (same
  backup, settings files kept). Before, only the loader and `host.dll` were written and each module needed its own
  click. Mods stay opt-in. The install dialog shows one row per plugin folder.
- Client bridge, WR Hunter replay download (`/v1/tmx/replay`): a `site` parameter (`tmnf`/`tmuf` or the Exchange
  host name, anything else is refused) picks the Exchange the plugin's list came from. An empty or failed TMX
  answer is tried once more on the same host; a 404 is passed on at once.
- Tooltips: one tooltip window only, hidden when the main window closes or loses focus. Two first hovers at once
  each built a window, and the extra one stayed on the desktop after closing (my test of 2026-11-30).
- New look: game pages with tabs (Overview, Mods, Performance, Settings), calmer panels, a solid Play button and one
  hero background; Home, News, Servers, Mods, Settings and Statistics rebuilt in the same style. The Horizon Client
  card fits narrow windows.
- Servers: the master server list (105 valid addresses) is bundled as seeds for the login-free server query; every
  server that answers is shown, servers that answered before are asked first. A server the launcher's own query
  already lists is not listed again from the hub.
- Horizon Client first setup: after an install, pick the menu look (theme, fullscreen or window, background dim,
  blur); the "Look" button on the game page card opens it again. On Linux the shared `host.json` is looked for inside
  the Wine prefix.
- TMX upload: TMLoader's `TmForever.exe` reports "tmnf" in TMUF too, so a TMUF-X track went to TMNF-X ("Could not
  find a track"). On that answer the upload is tried once on the other Forever Exchange.
- Performance: confirm buttons in the dialogs are primary buttons. A refused Cpu/Gpu synchro write (game running,
  folder not writable) puts the select back to the stored value and says why.
- Mods in a game folder only an admin may write (TMUF under Program Files): files are staged and copied in one
  elevated step (one UAC prompt), then compared. A cancelled prompt changes nothing.
- News: the own repositories (Horizon Client, Legacy Randomizer, Legacy Essentials, TM Horizon, TMX tools) are
  followed; GitHub is asked for fresh releases once an hour. Default hub URL is the production hub; old GitHub Pages
  URLs migrate on load.
- Statistics: Trackmania (2020) is no longer counted as ManiaPlanet.
- Name: exe version info and shortcuts say "TM Horizon Launcher"; the installer renames old "TM Horizon" shortcuts.
- **Race the record** (TMNF and TMUF): a map in the download list of the Maps page gets a "Race the record" button when TMX has a record replay for it. It downloads the record replay (through the same one-request-per-second TMX gate as the in-game TMX browser), saves it as `<map> - <driver>.Replay.Gbx` under `Tracks\Replays\Downloaded\` in the game's user folder and opens it the way maps are opened on Forever: a running game gets it handed over, otherwise the game starts with it through TMLoader. The game then shows its own "Play against / Watch" dialog. Nothing is written into the game and no ghost is drawn by the launcher.

## 0.5.5 "Launcher Preview" (2026-11-24)

Windows. The experimental Linux build stays at 0.5.3 for now. Built with `TMHUB_RELEASE_PREVIEW=1`. Release text:
`docs/release/notes-0.5.5.md`.

- TMX replay upload: the game's own autosave of a run waits up to 20 s for the full copy of the same run (Horizon
  Client's My Replays copy, or "Save replay"). Original and Sunrise autosaves carry no inputs (`validable="0"`,
  EventsDuration 0) and TMX refuses many of them; the full copy carries the inputs and is accepted. Without a full
  copy the autosave still goes after 20 s.
- TMX replay upload: a replay uploaded by hand goes to the Exchange of the game whose install holds the file, not
  to the site picked in the list (a Sunrise replay went to the Nations Exchange).
- Embedded browser: signing in on an Exchange site could hang on `/login?token=...` with "Loading..." forever.
  The browser goes to the site's home page after 5 s; the sign-in is set by then. The reachability check asks only
  the site root, so the sign-in hops are no longer reported as "not reachable".
- Horizon Client module list: a module switched on in the in-game menu shows as on (Horizon Client 0.3.3 loads it).
- Mods: a release with one file per game installs the file for the picked game; install folders are labelled by
  their folder name.
- Original: Play on a map starts the game when it is not running (it used to only save the map under Downloaded).
- Settings > Horizon Client: room between the port line, the games and Forget all.
- Maps explorer: Play brings the game window to the front. The launcher now allows the game process to take the
  foreground (Windows blocks that otherwise); hosts that send their process id get it for exactly that process.
- Report a problem: the zip now also holds the Horizon Client logs, settings and plugin versions of every ESWC, Sunrise
  and Original install (not only the picked game), crash files and minidumps next to them, the launcher's own logs and
  the TMX upload history. Keys, tokens, cookies, sessions and TMX logins in JSON files are replaced by `<removed>`.

## 0.5.4 "Launcher Preview" (2026-11-19)

Windows. The experimental Linux build stays at 0.5.3 for now. Built with `TMHUB_RELEASE_PREVIEW=1`. Release text:
`docs/release/notes-0.5.4.md`.

- Play button: a loading bar at the bottom of the button, 0 to 100 % with short hangs; full and still as soon as the
  game is open.
- Pages: choose which pages the sidebar shows, in the first-run wizard (presets Play, Modding, Everything) and later
  in Settings > Pages. Home, Library and Mods always stay. Links and tiles still open hidden pages.
- Statistics: extra replay folders per game (Settings > Statistics folders), so autosaves moved to other folders are
  still counted.
- Communities: the 100% TMX Project Discord has its right name; own entries are no longer pinned, the list is sorted
  by size and then by name.
- TMX replay upload: a replay whose header says `validable="0"` is no longer skipped. Every Original, Sunrise and ESWC
  autosave carries it and TMX accepts them; before, about two thirds of a session's runs were skipped with "TMX would
  refuse it". A replay file that cannot be read when it is found is tried again for two minutes and then noted in
  the history (it used to be dropped without a trace).
- TMX replay upload: a run on the player's own map is skipped only when TMX does not know the map (a validation or
  test drive); own maps that are on TMX still upload.
- Developer docs are English only.

## 0.5.3 "Launcher Preview" (2026-11-14)

Windows, plus Linux experimental (AppImage built on Ubuntu 22.04, Arch package), built with
`TMHUB_RELEASE_PREVIEW=1`. Release text: `docs/release/notes-0.5.3.md`.

- Server join on Nations/United Forever with a TMLoader profile (`launch::plan_join`, `joinwait.rs`): the game
  running, the join link goes to that copy (`TmForever.exe /useexedir /singleinst /url=...`, no TMLoader, no second
  game); the game closed, TMLoader starts it without the link, and the launcher sends the link once the game window
  has been up and answering for a while ("Joining when the game is ready", with "Join now" and "Cancel"). Before,
  TMLoader got `/url` at start: a second game when one was running, "unable to connect" when the join came before the
  online login. The link and the path taken go into `timings.log`. Instances with a TMLoader profile join the same way.
- United servers: a server that reports the United pack is joined with United Forever only; with only Nations
  installed the button says why it is off.
- Servers: ESWC rows of the hub list show players and mode as soon as the hub's query reaches the server (none do
  yet, see docs/hub/live-servers.md); room above "Events".
- Game page: the Performance card moved into the main column, so the side column is no longer twice as long.
- Legacy Essentials installs from `cheatoskar/legacy-essentials` (the renamed `eswc-autosave` repo).

## 0.5.2 "Launcher Preview" (2026-11-13)

Windows, plus Linux experimental (AppImage built on Ubuntu 22.04, Arch package), built with
`TMHUB_RELEASE_PREVIEW=1`. Release text: `docs/release/notes-0.5.2.md`.

- Linux (experimental): `latest.json` has a `linux-x86_64` entry for the signed AppImage, so the AppImage
  updates itself from inside the app (.deb, .rpm and the Arch package update through the package manager).
- Cpu/Gpu synchro (the game's GpuSync, default Immediate) on the Performance card and as a recommendation on every
  D3D9 game page: "Set 1 Frame" with backup and Undo, or the game's launcher where the file is not writable.
  Measured on TMNF with TM Vibrant Shaders: 50-70 FPS at Immediate, 90-105 FPS at 1 Frame.
- DXVK and skid marks in a Program Files game folder: one UAC prompt copies only the verified files
  (`elevate.rs`); the launcher itself stays unelevated.
- An open TMLoader window or tray icon no longer counts as a running game (DXVK, config, replays, Play state).
- TMNF/TMUF: "Start with the game's launcher" (TmForeverLauncher.exe), like ESWC.
- Performance card in the app's card and control style; Original gets the Cpu/Gpu synchro card; a line points to
  the in-game Smoothing switches of Horizon Performance.
- Skid marks show a game file that is already Clean as "Clean (game folder)" instead of "Classic".
- Servers: the ESWC master line says "Master server lists none · n known servers below" instead of "0 servers".
- Live servers: "Online only" on by default and remembered. Statistics: large play time as hours only.
- Communities: own 100% TMX / TM Horizon entry pinned for all five D3D9 games, all Discord invites refreshed.

## 0.5.1 "Launcher Preview" (2026-11-13)

Windows only, built with `TMHUB_RELEASE_PREVIEW=1`. Release text: `docs/release/notes-0.5.1.md`.

- Statistics and play time for every copy of a game (`copies.rs`): replays of all installs and instances, copy
  filter, play time from one watcher thread that also counts games started outside the launcher. Map table:
  "No respawns" filter, sort by respawns, map pictures from the own .Gbx or TMX through the hub image proxy.
- Openplanet plugins: Install, Update, Remove (only `<identifier>.op`, only from `cdn.openplanet.dev`) on the Mods
  list, plugin page, game page and "More projects"; undo entries in History.
- Map details (`packages/map-inspector`, `pages/MapDetails.tsx`, `mapinspect.rs`): local .Gbx offline, medals,
  checkpoints, blocks, 3D, top-down, height and build order. Reached from Map tools, the Maps shelf and the
  Statistics map rows.
- Installed skins & mods (`skinlib.rs`): ManiaPark downloads per game, On/Off, Remove to the recycle bin.
- Skid marks without admin: the TMLoader product "Skid Marks" (experimental; the game-file switch stays as fallback).
- .Gbx open-with (opt-in, `fileassoc.rs`, `gbxopen.rs`): per-user ProgID, copy picker, the old default put back
  when switched off.
- Horizon Client for TMNF/TMUF from the GitHub release (TMLoader product "Horizon Host"), checked against
  `manifest.json` and `SHA256SUMS.txt`; the Forever card reads status and updates from the manifest only.
- Game pages: "More projects" from the hub's link-only GitHub list (`/v1/github-projects`).
- Launcher updates: checks every 6 h, title bar pill, automatic install on close or at the next start (never
  while a game runs), "What's new" sheet, TM Horizon's own news pinned on the News page.
- Start screen until the app has painted; Discord "In TM Horizon" while only the launcher is open.
- Legacy Essentials: copy picker, never for StarForce copies or copies with Horizon Client, dinput8.dll only
  when the hub index names it. Versions 1.3.0 and 1.3.1 recognised by the DLL's SHA-256; release assets named
  `legacy-essentials-*` are accepted next to `eswc-autosave-*`.
- One control height per toolbar (`styles-controls.css`): buttons, selects, segmented toggles and chips in a page
  or section bar share `--bar-h`; `tools/shoot-051c.mjs` lists rows with mixed heights on every page.
- Statistics: the games' own campaign maps (author Nadeo) carry a "Campaign" badge; ManiaPlanet and Trackmania
  maps get their pictures and links from Mania Exchange / Trackmania Exchange; TMNF/TMUF play time from before
  TM Horizon comes from the game's own profile counter (chunk 0x0308C05F, only the player's own profiles).
- Server list: all servers asked at once (32 at a time, 1.5 s connect and 2.5 s answer), rows appear as servers
  answer, the last good answers show at once from disk; 94 servers in 3 s instead of 28 s.
- Own server, 100% TMX: the card names the real map modes, presets with readable names.

## 0.5.0 "Launcher Preview" (2026-11-12)

First public release, Windows only, published on GitHub and Discord. Built with `TMHUB_RELEASE_PREVIEW=1`.

- Release mode: no feature needs the TM Horizon Hub or my servers. Sign-in, claims, uploads to the hub, server
  registration, the reachability test and the public server list, event and server submission, the hub source
  and hub address settings are hidden; the Rust side refuses hub addresses and never calls them, the old hub data
  refresh and update check are off. Every host the build can contact: `docs/release/outbound-hosts.md`.
- Catalog filtered by licence in public builds (`packages/catalog/release-policy.json`): 17 Discord-only mods,
  8 mods from Google Drive / Yandex / archive.org shares without a licence and 5 GitHub entries without a licence
  are hidden; NewSnowCar and OpenAL 3D Audio are link-only; the Transformation Pack showcase (pictures without
  permission) is not used. Bundled logos of third-party mods and the Exchange screenshots are left out (the mods'
  own server icons are used). Openplanet plugins are linked, not downloaded.
- Horizon Client 0.3.0 on Nations/United Forever: its `settings`, `logs` and `data` folders next to the version
  folders were taken for versions ("settings" sorted last), so the card showed "No modules installed or available
  yet". Version folders now need their description.yaml; settings and logs are read where 0.3.0 writes them; the
  in-game menu's switch decides when TM Horizon has no own choice. "Applies from the next start" only shows for
  clients before 0.3.0 or modules marked `startup_only`.
- Settings > About: privacy note (no account, no telemetry, nothing sent to me, which services see your IP),
  trademark line, contact through GitHub issues (English, German, Polish, French).
- Updater: public key in `tauri.conf.json`, endpoint `releases/latest/download/latest.json` of cheatoskar/tm-horizon.
- Home: Play starts the game at once with the selected profile; the chevron next to it shows profile, installation
  and warnings first (the "Start directly from Home" setting is gone).
- Server hosting: busy default ports (the running game holds 2350/3450/5000) move the server to the next free set
  and the card says so; router ports are mapped before the server starts, the result (or the exact error) is shown,
  a failed mapping falls back to the server's own UPnP and is removed again when the start fails; a server found
  running after a launcher restart shows its renewed mapping; the firewall row says when the rules are missing.
- Pictures from the disk cache appear at once (no skeleton, no fade); only real downloads fade in.
- Site switcher: the bundled site icon first, the fetched one only for sites without it, .ico converted to PNG in
  the backend, and a fallback at every step.
- ManiaPlanet titles without their title pack: one hint card with Folder and Scan instead of the same text twice.
- No sample data in public builds (Profiles footer, Skins preview cards, overlay prototype, the host's example
  plugin); the build fails if sample strings end up in the bundle.
- Install dialogs: games a mod supports but that are not installed are shown greyed with "Not installed"; the
  download dialog says why a target is fixed.
- Spacing between text and buttons in emulator, classic and hint cards.
- Module icons: the Distinct set is the default (Saturn stays selectable; only a stored Saturn choice keeps it).
- Skid marks Classic/Clean switch for Nations and United Forever (merged from `skidmarks`).
- Openplanet counts as installed when Openplanet.dll is next to the game exe (the user folder only appears after
  the first start); the Mods card says "Installed" per game and leaves the top of "Installable first".
- Back on mod pages returns to the page you came from (with its scroll position); Mods only without one.
- TMX Play on tmnf/tmuf.exchange while the game runs: the site's own trackplay link goes to the running game.
- Scan drives: a folder counts only with the game's data next to the exe (GameData, or Packs for ManiaPlanet and
  Trackmania); exe-only folders (extracted patches, copies) are no longer listed, also from earlier scans.
- ESWC Autosave: the released DLL (no version resource) is recognised by its SHA-256, so 1.1.0 shows as current
  instead of an endless Update; an unknown build offers Reinstall.
- Get dialog: game picture on top, one full-width row per source (store, official download, community folder)
  with a short subtitle, same layout for every game; Trackmania Turbo also lists Ubisoft Connect.
- Add folder starts in the last added folder, else in C:\Program Files (x86).
- Installations: Hide per folder (remembered), "Hidden (n)" shows them again.
- New app icon D6a (centred Saturn): with TM from 64 px up (exe, installer, shortcuts), without TM at 48 px and
  below and inside the launcher.
- TrackMania Wii cover from GameTDB, TrackMania Turbo (DS) cover from IGDB (loaded once and kept, credited in Settings).
- Nations ESWC background: my own screenshot, now also in public builds.
- Horizon Client pairing: a game that was allowed once is accepted again without a new Allow (also when it lost
  its key); Remove in Settings ends it.
- Catalog release check (packages/catalog/check-release.mjs) runs in every public build.
- Name: the program is tm-horizon.exe and its data folders com.tmhorizon.launcher; the first start moves the old
  app.tmhub.launcher folders (settings, backups, instances, browser logins) and repoints the server autostart task
  and tmhub:// links. The installer closes and removes an old tm-hub.exe and repoints the shortcuts.
- Installer: installs over an older or the same version without uninstalling (data stays), asks once before a
  downgrade; finish button Fertigstellen / Finish / Terminer / Zakończ with "Start TM Horizon"; French and Polish.
- First start finds copies in Games folders (home, Documents, drive roots; two levels, exe plus game data), so
  Sunrise, Original and ESWC copies show up without a drive scan. The personal ESWC path is gone.
- Auto-upload also watches GameData\Tracks\Replays\My Replays (ESWC Autosave 1.2.0 saves Sunrise/Original bests there).
- Nations ESWC "Get": no link to patched exes; not sold anymore, Add folder.
- Mod list from the production hub's signed index on hub.tm-horizon.com (on by default in this build, checked with
  the pinned key, cached, every 6 h). With at least one project the index is the list (the bundled catalog fills
  fields for the ids it names); empty, invalid or offline: the bundled catalog. Settings > About says so.
  Withdrawn ids stay hidden, entries without a bundled match use the index's own catalog entry, browser add-ons
  never get a game install from the index (tested against the production index, seq 18).
- Catalog audit: 28 dead entries removed, 10 duplicates merged into their main entry, 16 Discord-only mods hidden,
  new addresses for GBX Explorer, TrackMania Hub and the MX API docs, Linesight is a Nations Forever tool,
  Ultimate Medals and RMC are mods.
- ManiaPlanet titles not added yet: one hint card with Open ManiaPlanet (starts it without a title; the page
  scans again when it closes) and Scan.
- Map tools: gbx.tools was only a placeholder page; the switcher now lists GBX Explorer, the 3D viewer,
  Revalidate and Nations Converter (subdomains of gbx.tools).
- Horizon Client releases are read from cheatoskar/horizon-client (the old repository name never existed on
  GitHub); without a release the switch says so instead of doing nothing.

## 0.4.0 release candidates (test builds, not published; all of it is in 0.5.0)

- 0.4.0-rc.4 (feedback on rc.3):
  - Statistics redesigned: one tile per game on its cover (click filters the page), a year calendar of saved runs or
    play time, runs and new bests per month next to play time per day or week, the most played maps with their TMX
    picture (click opens the map on TMX), the map table. Map names taken from file names lose the driver suffix
    (`Dirt cut track_cheatoskar`). The replay reader no longer runs at launcher start before Statistics was opened
    once; it uses one thread (two on 8+ cores), pauses between files, and remembers folder listings (a folder is
    listed again only when it changed; Reload lists everything).
  - Horizon Host is called Horizon Client everywhere players see it (TMLoader shows "Horizon Client"; its folder stays
    "Horizon Host"). The Horizon modules view starts with the client's logo, text and menu pictures.
  - TMX Play on Nations ESWC and Sunrise: the map is saved under Downloaded and a running game with Horizon Client
    opens it from its main menu (bridge event play_map); a running game without it is never started twice; Original
    saves and says where. The Play button on the exchanges looks like the site's own buttons and says "Play in TM
    Horizon".
  - Site switcher on the Maps page: every site once, in Exchanges, Tools, Community and skins; sites for several games
    get game chips. GBX tools and Map Inspector have own icons when the site gives none; a site without an icon is
    asked again after a week, not on every start.
  - Signing in on an embedded site reloads pages of that site family that were loaded before (no manual reload).
  - All toolbars (servers, news, mods) use one control height; the Maps browser bar has one height too.
  - TM Vibrant Shaders page: the black hole loop picture as cover, the rain pictures in, older comparisons and the old
    menu out; the README picture strip is left out when a showcase has its own gallery.
  - "Recommended for your game" hides what is done already: Highlands in the TMUF folder (or installed through TM
    Horizon), Horizon Client on for the game or profile, the Steam fix applied.
  - Horizon Client card on the game page in one row with an on/off switch; modules and "Advanced" fold out. Module
    switches react at once (the save runs in the background and springs back on an error). Slow commands (folder
    scans, hashing, downloads, dialogs) no longer hold the launcher's command threads.
  - Module icons: our Saturn set (default) or a distinct set (Settings, Look).
  - TrackMania Highlands: TM Horizon checks TmHighlands.zip from ModDB (size, MD5, SHA-256), shows its readme and
    credits, checks free space, unpacks only GameData and keeps the two game files it replaces (Undo restores them).
    Highlands is detected by its environment collection and car (also after the official installer) and can be switched
    off and on without uninstalling.
  - TrackMania Original: TMORIGINAL.EXE names the folder (no second entry for a TrackMania.exe beside it); the Online
    Patch v2 exe is the one Horizon Client supports, other Original exes are play-only; TMX Play sends the map to a
    running Original with Horizon Client too.
  - Picture cache (covers, thumbnails, icons): at most 300 MB, least recently used out first; pictures older than 30
    days are fetched again in the background; Settings shows the size with a Clear button.
  - The Autosave module is called "Autosave & Login-Fix" on the game page card, in the Horizon modules list and in
    messages, also when an older client install still says "ESWC Autosave". TM Horizon's own TMLoader product shows as
    "Horizon Client" with the client logo in the Mods list, also for older installs named "Horizon Host".
  - Website: TM Vibrant Shaders, TMFOXR and Twinkie pages with their showcase pictures (TMVS: the catalog's ten pictures,
    my four photos first, also in the Gallery tab), Horizon Client name and icon, TrackMania DS, Turbo (DS) and Wii game
    pages, download badges.
- Media page no longer freezes the launcher with many screenshots: the grid shows small JPEG previews made in a
  background thread (cached under the app's cache folder, cleaned when files go, 300 MB cap) instead of the 11 MB
  TMVS BMPs, and only the rows near the view are drawn. BMP and TGA open in the viewer as a JPEG copy (TGA had no
  preview before). Each section says which key or mod makes the files, with a link to TM Vibrant Shaders and to the
  clip setup.
- 0.4.0-rc.3: classic and console games. TrackMania (2003) is found and started directly (no mods, card says why);
  TrackMania Turbo also in Ubisoft Connect folders; TrackMania DS / Turbo (DS) in melonDS and TrackMania Wii / Build to
  Race in Dolphin (emulator picked, found or downloaded on demand with a pinned checksum; your own dump, never a ROM
  download, with a step-by-step dump guide). Steam fix for Steam TMNF/TMUF (Nadeo.ini with backup and undo, Nadeo's
  2010 update checked and run). "Recommended for your game" (Steam fix, TrackMania Highlands ZIP, Horizon Client;
  nothing installed by itself). TrackMania United hint on the TMUF page and in the wizard.
- Server hosting after the first LAN test: only real maps (name and GBX class checked; replays never become server
  maps, old server.json cleaned with a backup), maps without author time marked "Nicht validiert", new map step with
  sources and server list side by side, TMX map/pack import into the server's own folder, recent players with their
  last nickname, and a console tab for a running server (players kick/ban/spectator, chat, next/restart/jump, time
  limit, live log).
- User agent everywhere `TM-Horizon/<version> (+https://tm-horizon.com)`; privacy pages and the third-party API page say so.
- Statistics, replay archive search and the TMX folder upload read TMNF/TMUF replays again: most of them carry the old
  class id 0x2407E000 in the file header and were skipped (statistics showed almost nothing for Forever). The header
  cache is rebuilt once (version 4).
- Website: new launcher pictures in the home carousel (English and German), taken from rc.3.

- 0.4.0-rc.2 fixes: the game strip on the dashboard shows covers for ESWC, Sunrise and Original (cropped box art);
  the news date chips are as tall as the search field; the Servers button is one control height; sidebar labels over the
  embedded TMX page are drawn in a small native tooltip window (the page no longer shifts); TMX "Play" says where the
  map is when the game has no /file switch.
- Statistics: replay headers are cached on disk (path, size, time; versioned, corruption-safe) and read in a background
  thread (low priority, started after the launcher is up); the page shows cached numbers at once with an "updating" line.
  A game selector with "All games" (the same run in several folders counts once), TrackMania format codes in map names,
  a source line per section, 30/90-day play time, runs and new bests per month, most-run maps. Your own replays are
  found by the autosaves' logins and by the dominant driver login (before, replays saved under another login than the
  autosaves' counted as foreign: mostly 0).
- Horizon Client card: modules and mods are listed separately (modules = the ten built into the client, rule in
  packages/shared/src/horizon.ts), the folder is named, the source is one small line, no greyed "Clips"/"Randomizer"
  rows; TMX upload settings are linked from the Maps page and the card.
- Showcase pages for mods: an author designs a page from blocks (hero, feature grid, gallery, before/after slider, video,
  text, compatibility, hotkeys, latest changes, FAQ, buttons) with an accent colour. It shows above the usual sections of
  the mod page in the launcher and on the website; no showcase, same page as before. From `showcase.json` in the
  repository (or `showcase` in `plugin.json`) or from the Showcase tab of the dev portal with a live preview. No HTML or
  scripts from authors; videos load only after a click. Examples: TM Vibrant Shaders, 100 TMX Bingo Plugin, ESWC Autosave.
  See docs/hub/showcase.md.
- Related links per mod ("Dazu gehört"): companion page, docs, Discord, source, website on the mod page (companion first,
  as a big button). Installed mods with a companion page get an "Open <label>" button on the game page, in the embedded
  browser when the site is one it lists. Field `links` in the catalog, `links.related` in the hub (portal form, API,
  import from `plugin.json`). See docs/hub/related-links.md.
- TM Vibrant Shaders page: tabs Presets, Looks and Packs. Built-in presets with their pictures plus a community list
  (a GitHub repository or a folder on this PC): install with SHA-256 and content checks, remove only what TM Horizon
  installed, check a share code, prepare a GitHub issue to share a preset. See docs/hub/tmvs-content.md.
- Portal: importing a repository with several release files needs a choice (also checked on the server); a repository
  that already is a hub project (catalog entry) offers "Claim this project" instead of creating a second one.

- TMX replay auto-upload (off by default): per-game switch "Upload new personal bests to TMX" in Settings.
  TMNF/TMUF finishes come from the 100% TMX mod (Allow in the game once), ESWC/Sunrise/Original replays from
  the replay folder and Horizon Host. Uploads run in a hidden page of the embedded browser with the TMX login
  there; no password or cookie leaves it. Queue with retries, history with links, "Upload replay…" by hand.
  The TMX Universal Track Downloader extension hands over to TM Horizon while this is on, so nothing is
  uploaded twice. See docs/design/tmx-autoupload.md.

## 0.3.0-beta.1

First public beta. The launcher was local only before; this is the first build I publish.
Not code-signed on Windows yet (SmartScreen: More info, Run anyway), see the README.

### Launcher

- I renamed the app to TM Horizon and gave it a new logo, a Game/TAS switch and a light theme.
- Home follows the game I picked; Play opens its start panel first. Home shows Discord communities, live
  servers and upcoming events of that game.
- News page with exchange news, mod releases and recording cards. Mod pages render the README as Markdown and
  show GitHub releases.
- Pages are fluid and full width, images show a skeleton and retry, and a page error shows a message instead of
  a black window.
- Settings: game shown at start, start directly from Home (off by default), language, theme.
- Separate installations per profile: hard-linked game folders with copy-on-write.
- Drive scan starts with the known game places, shows a count and can be cancelled; "Add game" is on Library.

### Mods

- One mod list with install types (TMLoader products, plain files, TMInterface plugins and scripts, ESWC proxy
  DLLs), fuzzy search, sorts, collections and icons.
- Installer for catalog mods with backups and restore; missing requirements (TMUnlimiter, CoreMod, ...) are
  installed and ticked in the chosen profiles. "Install into" picks the profiles a new mod is switched on in.
- Updates for mods installed outside TMLoader (install records, GitHub checks), Update all, auto-update and
  rollback, warnings about file conflicts.
- Guided TMLoader setup: the official installer link is read from tomashu.dev and downloaded from his hosts
  only, after I agree.
- `tmhub://install` and mod links open the catalog entry; ESWC Autosave on the ESWC page.

### Hub

- TM Horizon Hub as a data source: signed index checked in Rust, hub badge on entries, revoked versions are
  never updated and a banner offers Remove.
- Server for the hub and a developer portal (projects, import, editor, account, public page) with upload checks,
  moderation and a statement of reasons for suspended accounts. Not deployed yet.
- TMNF/TMUF master server client in `packages/tmf-master` (no live requests yet).
- Exchange event posts show up as events on Servers and Home.

### Linux

- Linux platform layer: Wine and Proton prefixes, Steam game exes in their own Proton prefix, self-update for
  the AppImage.
- Packages: AppImage, .deb, .rpm and two PKGBUILDs (`packaging/arch/`).
- Website with a download page and the new branding.

### Safety

- Nothing inside the ESWC StarForce folder is opened or started and no `dinput8.dll` is touched; ESWC proxy-DLL
  mods are installed with backups.
- Every replaced file is backed up first; downloads are https only and checked against SHA-256.
- Hub installs record the real version; the hub server blocks private-range and redirecting URLs (SSRF) and
  uses a strict CSP.
- The public build leaves out art I may not ship (TMX header contest banners, box covers, ESWC hero).

### Added in the last round

- Mods: the list sorts "Installable first" by default (Openplanet on top, then what TM Horizon installs itself,
  "open page only" last). Every card opens a mod page, also catalog mods and Openplanet plugins.
- Always Official installs as a TMLoader mod: TM Horizon also reads BigBang1112's TMLoader server. The standalone
  build stays an option on its page, which shows which type is installed.
- ESWC Autosave installs and updates from its mod page through the ESWC dialog (confirmation, backup); an
  existing install is recognised.
- Openplanet for Trackmania (2020) and ManiaPlanet: detection with version, update hint, and a guided install with
  the official installer from openplanet.dev after I agree. Plugin installs offer Openplanet first. Plugins are
  now looked for in the right folder (user profile, not Documents).
- News: one filter per game, mod releases sorted to the games they work with, an honest empty state.
- Maps: "Play in <game>" buttons on the TM-Exchange sites in the embedded browser; map tools (100tmx Map Inspector,
  gbx.tools) and a file info card for local .Gbx files.
- Separate installations of Forever can start with a TMLoader profile through their own TMLoader copy (not tested
  with a real start yet).
- Servers: the TMNF/TMUF list can come from the hub (`/tmf/servers`, off unless the hub turns it on).
- Hub: Discord-only mods can be claimed with a Discord login once their poster's id is known.
- Catalog: TrackMania Highlands (download link still missing) and an Environments collection; TM Clips no longer
  shows the TMVS repository's stars as its own.
- `docs/legal/permissions.md`: every third party I use, with licence status and whom to ask before a release.
