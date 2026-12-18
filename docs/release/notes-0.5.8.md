# TM Horizon 0.5.8 – Launcher Preview

One launcher for every TrackMania game on Windows, and experimentally on Linux. This is a preview: things will
break, please report them in the GitHub issues.

## Install

**Windows:** download `TM-Horizon_0.5.8_x64-setup.exe` below and run it (no admin needed). The installer is not
code-signed: SmartScreen shows "Windows protected your PC", click "More info", then "Run anyway". Check the download
against `SHA256SUMS` if you like. If you already have 0.5.0 or newer, the app updates itself (Settings > Updates).

**Linux (experimental):** download `TM-Horizon_0.5.8_linux-x86_64-experimental.AppImage`, check it against
`SHA256SUMS-linux`, make it executable and start it. Needs glibc 2.35 or newer (Ubuntu 22.04 and newer, Fedora,
current Arch). Arch Linux: `tm-horizon-0.5.8-1-x86_64-experimental.pkg.tar.zst` (`sudo pacman -U <file>`). The
games run through Wine or Proton. Not tested on real Linux hardware yet, only in WSL.

## New in 0.5.8

- **Mods update by themselves:** at start, TMLoader mods in your profiles and the Horizon Client get the newest
  version (not while the game runs). Turn it off in Settings > Updates > "Auto-update mods".
- **Horizon Client update** shows its progress and no longer asks for profiles. It is much faster.
- **New mod:** BlockMover for the TMNF track editor.
- **More TMLoader servers:** Cinemania, LouisMod, Twinkie, TMFLiveReplay and ForeverRPC.
- **Mods in the sidebar** always opens the mod list, with your search kept.
- **Play right after the start** works, without "Not installed" while the first scan runs.
- **Recommended** no longer offers Highlands when it is installed.
- **New button style:** outline, filled on hover.
- **TMX upload:** switching the TMX Upload module off in the game also switches the upload off in TM Horizon
  (needs the next Horizon Client).

## Privacy

No account and no telemetry. TM Horizon loads the mod list (the hub's signed index), the "More projects" lists and
covers and map pictures through its image proxy from tm-horizon.com; that server sees your IP address. Apart from
that it only talks to the services you use through it (GitHub, the Exchange sites, ManiaPark, Openplanet, the
TMLoader mod servers, Steam/IGDB covers, Nadeo's download servers, the game servers in your list); like any website
they see your IP address.

Not affiliated with Ubisoft or Nadeo. TrackMania is a trademark of Ubisoft.

Built with Claude Code as a tool.
