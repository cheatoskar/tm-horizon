# TM Horizon 0.5.9 – Launcher Preview

One launcher for every TrackMania game on Windows, and experimentally on Linux. This is a preview: things will
break, please report them in the GitHub issues.

## Install

**Windows:** download `TM-Horizon_0.5.9_x64-setup.exe` below and run it (no admin needed). The installer is not
code-signed: SmartScreen shows "Windows protected your PC", click "More info", then "Run anyway". Check the download
against `SHA256SUMS` if you like. If you already have 0.5.0 or newer, the app updates itself (Settings > Updates).

**Linux (experimental):** download `TM-Horizon_0.5.9_linux-x86_64-experimental.AppImage`, check it against
`SHA256SUMS-linux`, make it executable and start it. Needs glibc 2.35 or newer.

## New in 0.5.9

- **OpenTMF:** install, start and remove OpenTMF (open-source rewrite of TMNF, with split-screen) from the library.
  The page also shows its mods; you install them in OpenTMF itself.
  Its game modes can be switched on there as soon as your OpenTMF version has them.
  It uses the files of your TMNF or TMUF. Windows only for now.
- **TMX upload no longer stops silently:** TMX signs you out after a while, and replays then waited without a word. Now the
  game and the launcher tell you, with a Sign in button. TMX errors are tried again sooner.
- **One TMX sign-in for all games:** sign in to one exchange, the others follow by themselves.
- **Smoothed replays from TMVS** are never uploaded to TMX.
- **Several copies of ESWC, Original or Sunrise:** replays from all of them are uploaded, not only from the one Play starts.
- **Signed out of TMX?** Signing in in TM Horizon's browser sends the waiting replays at once.
- **The built-in browser** opens itself again when an overlay like RivaTuner crashes it, instead of loading forever.
- **Play right after the start** also works for ESWC, Original and Sunrise.
- **Library** in the sidebar always opens the library, and pages keep their full size after maximizing.

## Privacy

No account and no telemetry. TM Horizon loads the mod list (the hub's signed index), the "More projects" lists and
covers and map pictures through its image proxy from tm-horizon.com; that server sees your IP address. Apart from
that it only talks to the services you use through it (GitHub, the Exchange sites, ManiaPark, Openplanet, the
TMLoader mod servers, Steam/IGDB covers, Nadeo's download servers, the game servers in your list); like any website
they see your IP address.

Not affiliated with Ubisoft or Nadeo. TrackMania is a trademark of Ubisoft.

Built with Claude Code as a tool.
