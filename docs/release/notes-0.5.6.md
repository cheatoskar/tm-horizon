# TM Horizon 0.5.6 – Launcher Preview

One launcher for every TrackMania game on Windows, and experimentally on Linux. This is a preview: things will
break, please report them in the GitHub issues.

## Install

**Windows:** download `TM-Horizon_0.5.6_x64-setup.exe` below and run it (no admin needed). The installer is not
code-signed: SmartScreen shows "Windows protected your PC", click "More info", then "Run anyway". Check the download
against `SHA256SUMS` if you like. If you already have 0.5.0 or newer, the app updates itself (Settings > Updates).

**Linux (experimental):** download `TM-Horizon_0.5.6_linux-x86_64-experimental.AppImage`, check it against
`SHA256SUMS-linux`, make it executable and start it. Needs glibc 2.35 or newer (Ubuntu 22.04 and newer, Fedora,
current Arch). Arch Linux: `tm-horizon-0.5.6-1-x86_64-experimental.pkg.tar.zst` (`sudo pacman -U <file>`). The
games run through Wine or Proton. Not tested on real Linux hardware yet, only in WSL.

## New in 0.5.6

- **Home:** Active mods shows Horizon Client and its switched-on modules on ESWC, Sunrise and Original.
- **Horizon Client on ESWC, Sunrise and Original:** installing or updating it now puts in every module of the
  package (Autosave, Controller fix, WR Hunter and the others). Before, each module needed its own click. Your
  module settings are kept. Mods stay your choice.
- **WR Hunter:** the record replay comes from the Exchange the list came from, and an empty answer from TMX is
  tried once more. Downloads that failed before now work.
- **Tooltips** no longer stay on the desktop after the launcher is closed. They hide when the window loses focus.
- **New look:** game pages have tabs (Overview, Mods, Performance, Settings), calmer panels, a solid Play button
  and one hero background. Home, News, Servers, Mods, Settings and Statistics follow the same style.
- **TMX upload:** a replay goes up as the game names it (map and time), not under the autosave's file name.
- **Servers:** the list asks about 100 known United and Nations servers directly and shows the ones that answer,
  with name, players and mode. Servers that are down stay hidden. A server is no longer listed twice.
- **Horizon Client first setup:** after installing it, you pick the menu look. On Linux it finds the client's
  settings inside the Wine prefix.
- **Race the record:** downloads the fastest TMX replay of a TMNF/TMUF map and opens it in the game, which then
  offers "Play against".
- **TMX upload:** a Forever replay goes to the Exchange its track is on (a TMUF track went to TMNF-X before).
- **Performance:** the confirm buttons stand out. If the Cpu/Gpu synchro cannot be changed because the game is
  running, you see "Close the game first." and the old value stays selected.
- **Mods in a game folder that needs admin rights** (for example under Program Files): one Windows prompt, then
  the files are checked.
- **News** also follows my own projects (Horizon Client, Legacy Randomizer, Legacy Essentials, TM Horizon).
- **Statistics:** Trackmania (2020) play time no longer counts as ManiaPlanet.
- **Statistics:** replays of Nations ESWC, Sunrise and Original are read again (they all counted as empty).
- The app is named "TM Horizon Launcher" everywhere (exe info, shortcuts).

Works best with **Horizon Client 0.4.0** (the launcher offers the update on the game page).

## Privacy

No account and no telemetry. TM Horizon loads the mod list (the hub's signed index), the "More projects" lists and
covers and map pictures through its image proxy from tm-horizon.com; that server sees your IP address. Apart from
that it only talks to the services you use through it (GitHub, the Exchange sites, ManiaPark, Openplanet, the
TMLoader mod servers, Steam/IGDB covers, Nadeo's download servers, the game servers in your list); like any website
they see your IP address.

Not affiliated with Ubisoft or Nadeo. TrackMania is a trademark of Ubisoft.

Built with Claude Code as a tool.
