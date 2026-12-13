# TM Horizon 0.5.7 – Launcher Preview

One launcher for every TrackMania game on Windows, and experimentally on Linux. This is a preview: things will
break, please report them in the GitHub issues.

## Install

**Windows:** download `TM-Horizon_0.5.7_x64-setup.exe` below and run it (no admin needed). The installer is not
code-signed: SmartScreen shows "Windows protected your PC", click "More info", then "Run anyway". Check the download
against `SHA256SUMS` if you like. If you already have 0.5.0 or newer, the app updates itself (Settings > Updates).

**Linux (experimental):** download `TM-Horizon_0.5.7_linux-x86_64-experimental.AppImage`, check it against
`SHA256SUMS-linux`, make it executable and start it. Needs glibc 2.35 or newer (Ubuntu 22.04 and newer, Fedora,
current Arch). Arch Linux: `tm-horizon-0.5.7-1-x86_64-experimental.pkg.tar.zst` (`sudo pacman -U <file>`). The
games run through Wine or Proton. Not tested on real Linux hardware yet, only in WSL.

## New in 0.5.7

- **Update all:** the Mods tab of a game page updates every TMLoader mod of the profile that has a newer version
  in one go. A failed one says so and the rest go on.
- **TMX upload after a crash:** a crash, a reboot or an empty battery no longer makes old replays new. Before, the
  next start could try to upload every replay again.
- **TMX upload off means off:** switching a game off drops its waiting uploads at once, and the in-game TMX Upload
  module (Horizon Client 0.4.3) shows "Uploader: off in TM Horizon".
- **TMX upload notes** ("Replay uploaded to TMX", "Upload failed") only show in the game the replay came from.
- **Profiles:** TMLoader profiles with TMInterface show again in play mode, greyed and marked "TAS only"; one click
  opens them in TAS mode. A new profile with a name that exists already is refused instead of saved as "Default (2)".
- **Home:** Active mods on Nations ESWC, Sunrise and Original lists Horizon Client with its modules and mods such as
  TM Vibrant Shaders. The news card no longer starts with a blank gap.
- **Nations ESWC in Program Files:** a copy without StarForce in `C:\Program Files (x86)\TrackMania Nations ESWC`
  (the unofficial 1.80 patch) is a normal ESWC copy now. The StarForce original there stays blocked, and the note
  links the Windows 10 version.
- **StarForce copies anywhere** (the game exe has StarForce sections) are never started and get no mods, wherever
  they are installed.
- **Horizon Client:** Game settings counts as part of the client, so a client update updates it too.
- **Openplanet plugin pages** look like the other mod pages.

Works best with **Horizon Client 0.4.3** (the launcher offers the update on the game page).

## Privacy

No account and no telemetry. TM Horizon loads the mod list (the hub's signed index), the "More projects" lists and
covers and map pictures through its image proxy from tm-horizon.com; that server sees your IP address. Apart from
that it only talks to the services you use through it (GitHub, the Exchange sites, ManiaPark, Openplanet, the
TMLoader mod servers, Steam/IGDB covers, Nadeo's download servers, the game servers in your list); like any website
they see your IP address.

Not affiliated with Ubisoft or Nadeo. TrackMania is a trademark of Ubisoft.

Built with Claude Code as a tool.
