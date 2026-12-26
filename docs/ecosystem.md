# How my projects fit together

One picture for the question "which part is what, and what runs with what".

![Three groups of games, inside each what loads the mods, inside that the mods. Below them OpenTMF with its features and game modes, then the launcher, 100% TMX, the Map MCP and TrackMania Exchange.](images/ecosystem.png)

In short:

- **TM Horizon Launcher** is the program on your desktop. It starts the games and installs most of the mods. **Horizon Client** is the menu inside the game. Neither needs the other.
- What loads the mods depends on the game: the **Legacy Loader** in Original, Sunrise and Nations ESWC, **TMLoader** (by Tomashu) in Nations and United Forever.
- The **Legacy Loader** has no repo of its own. It is one small file, `dinput8.dll`, in the [horizon-client](https://github.com/cheatoskar/horizon-client) repo and in its downloads.
- **OpenTMF** is not a mod. It is a client of its own that plays Nations and United Forever tracks with the files of your installed game. Horizon Client is built in there: the same menu, and plugins from the same source code. DLL mods for the original game do not run in it.
- **TM Vibrant Shaders** exists on every side: as a mod, as plugins for Horizon Client and as a shader pack for OpenTMF.
- **100% TMX** is the website [100tmx.com](https://100tmx.com) and the public servers with random maps. The bingo boards in the game come from there.
- **[trackmania-internals](https://github.com/cheatoskar/trackmania-internals)** is an ongoing collection of how the games work inside, for people who make mods: addresses, structures, file formats and physics.
- Planned, not built yet: Horizon Client for TrackMania 2, and the **Map MCP**, with which an AI can build tracks and look at them in OpenTMF. The track files are meant for Nations and United Forever too.

## Plugins, and where they run

| | Plugin | Original, Sunrise, Nations ESWC | Nations, United Forever | OpenTMF |
|---|---|---|---|---|
| <img src="images/ecosystem/tmx-browser.png" width="26" alt=""> | TMX Browser: find and play maps from TMX | ✓ | ✓ | ✓ |
| <img src="images/ecosystem/wr-hunter.png" width="26" alt=""> | WR Hunter: splits against your best and the record | ✓ | ✓ | ✓ |
| <img src="images/ecosystem/input-display.png" width="26" alt=""> | Input Display: steering, gas and brake on screen | ✓ | ✓ | ✓ |
| <img src="images/ecosystem/randomizer.png" width="26" alt=""> | Legacy Randomizer: random maps against the clock | ✓ | experimental | ✓ |
| <img src="images/ecosystem/scripts.png" width="26" alt=""> | Horizon Scripts: small mods as text files | ✓ | ✓ | ✓ |
| <img src="images/ecosystem/editor-tools.png" width="26" alt=""> | Editor Tools: copy, move, mirror and fill in the track editor | ✓ | ✓ | – |
| <img src="images/ecosystem/tmx-upload.png" width="26" alt=""> | TMX Upload: hands your replays to the launcher or the browser extension | ✓ | ✓ | – |
| <img src="images/ecosystem/performance.png" width="26" alt=""> | Horizon Performance: frame times and frame limiter | ✓ | ✓ | – |
| <img src="images/ecosystem/essentials.png" width="26" alt=""> | Legacy Essentials: autosave, controller fix, login fix | ✓ | – | – |
| <img src="images/ecosystem/bingo.png" width="26" alt=""> | Bingo: a card of TMX maps, alone or on 100tmx.com | next version | next version | – |

All of Horizon Client is experimental in Nations and United Forever. TrackMania 2, Turbo and Trackmania (2020) have no Horizon Client.

## OpenTMF: what is in it

A new, highly moddable open-source client in Rust for Nations and United Forever, with the original physics bit for bit and, in my benchmark on C15-Speed, 8 to 10 times the frame rate. Runs on Windows and Android, experimental on Linux and macOS.

| Game mode (preview) | |
|---|---|
| Kart Items | Item boxes on any track, single races or a cup. Eight items: green, triple, red and blue hubcap, banana peel, star, turbo and bomb. Five extra, off at first: shield, brake trap, recoil, winch and fence. |
| Portals | Shoot two linked portals onto road, walls or ceilings and drive through at full speed. |
| Collisions | Cars touch, push and spin each other, in split-screen and on servers. |
| Co-op | Tracks for two with fire and water fields, pressure plates and gates. |
| 3D Tracks | Drive on your own 3D models. |
| First Person | The view from the driver's seat, also together with the other modes. |

Times driven with a game mode never count as normal records. More, with pictures: [OpenTMF](https://github.com/cheatoskar/OpenTMF#mods--plugins).

## What runs together

| Together | |
|---|---|
| Horizon Client and TM Vibrant Shaders | Yes. Use TM Vibrant Shaders alone or as Horizon plugins, not both. |
| Horizon Client and Legacy Essentials | One is enough, the client has it inside. |
| Horizon Client and other people's mods | Forever: TMLoader loads them all. Original, Sunrise and Nations ESWC: from the next version on, through a mods folder. Whether two mods get along depends on them. |
| TM Vibrant Shaders and [TrackMania Forever OpenXR](https://github.com/jiink/TrackManiaForeverOpenXR) (VR, by jiink) | Yes, both through TMLoader. The menu shows in the headset; the effects in VR are experimental and off at first. |
| The same two and Horizon Client | Not confirmed yet. |
| TM Vibrant Shaders for TrackMania 2 and the [VR mod by galolonca](https://github.com/galolonca/Native-OpenXR-TM2-SM-Storm-for-ManiaPlanet) | One or the other, both are a `d3d11.dll`. The VR mod has the TrackMania 2 part of TM Vibrant Shaders built in. |
| galolonca's VR mods for [Turbo](https://github.com/galolonca/TrackMania-turbo-full-vr-mod) and [Trackmania (2020)](https://github.com/galolonca/TrackMania2020-vr-OpenXr-mod) | On their own, none of my mods run in these games. |

## Where things are

| Project | Repo |
|---|---|
| TM Horizon Launcher | [tm-horizon](https://github.com/cheatoskar/tm-horizon) |
| Horizon Client with its plugins and the Legacy Loader | [horizon-client](https://github.com/cheatoskar/horizon-client) |
| Legacy Randomizer | [legacy-randomizer](https://github.com/cheatoskar/legacy-randomizer) |
| Legacy Essentials | [legacy-essentials](https://github.com/cheatoskar/legacy-essentials) |
| TM Vibrant Shaders, and its presets | [TM-Vibrant-Shaders](https://github.com/cheatoskar/TM-Vibrant-Shaders), [tmvs-presets](https://github.com/cheatoskar/tmvs-presets) |
| OpenTMF | [OpenTMF](https://github.com/cheatoskar/OpenTMF) |
| 100% TMX servers, and the older bingo mod | [100-TMX-Server](https://github.com/cheatoskar/100-TMX-Server), [100-TMX-Bingo-Plugin](https://github.com/cheatoskar/100-TMX-Bingo-Plugin) |
| Map MCP (today an older experiment) | [trackmania-map-mcp](https://github.com/cheatoskar/trackmania-map-mcp) |
| Notes on how the games work, for mod developers | [trackmania-internals](https://github.com/cheatoskar/trackmania-internals) |

The picture is made from [design/ecosystem.html](design/ecosystem.html).
