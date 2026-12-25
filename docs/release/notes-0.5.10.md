# TM Horizon 0.5.10 – Launcher Preview

One launcher for every TrackMania game on Windows, and experimentally on Linux. This is a preview: things will
break, please report them in the GitHub issues.

## Install

**Windows:** download `TM-Horizon_0.5.10_x64-setup.exe` below and run it (no admin needed). The installer is not
code-signed: SmartScreen shows "Windows protected your PC", click "More info", then "Run anyway". Check the download
against `SHA256SUMS` if you like. If you already have 0.5.0 or newer, the app updates itself (Settings > Updates).

**Linux (experimental):** download `TM-Horizon_0.5.10_linux-x86_64-experimental.AppImage`, check it against
`SHA256SUMS-linux`, make it executable and start it. Needs glibc 2.35 or newer (Ubuntu 22.04 and newer, Fedora,
current Arch). The games run through Wine or Proton. Not tested on real Linux hardware yet.

## New in 0.5.10

- **The Horizon Client updates itself in every game,** now also in ESWC, Sunrise and Original. TM Horizon checks at its
  start, not while a game runs. On by default; turn it off in Settings > Updates > "Auto-update mods".
- **Editor Tools:** the new plugin of Horizon Client 0.4.6. Mark, copy, move, mirror and fill blocks in the track editor
  of all five old games. Off until you switch it on.
- **4 GB of memory** for ESWC, Sunrise and Original (game page, Performance). Try it if textures turn black or the game
  runs out of memory. Off by default, because it changes one bit of the game's exe; switching it off gives you the
  identical file back. So far only tried in Original. Needs Horizon Client 0.4.6 if the client is installed.

## Privacy

No account and no telemetry. TM Horizon loads the mod list (the hub's signed index), the "More projects" lists and
covers and map pictures through its image proxy from tm-horizon.com; that server sees your IP address. Apart from
that it only talks to the services you use through it (GitHub, the Exchange sites, ManiaPark, Openplanet, the
TMLoader mod servers, Steam/IGDB covers, Nadeo's download servers, the game servers in your list); like any website
they see your IP address.

Not affiliated with Ubisoft or Nadeo. TrackMania is a trademark of Ubisoft.

Built with Claude Code as a tool.
