# How my projects fit together

One picture for the question "which part is what, and what runs with what".

![Four columns, one per group of games. Above them the launcher, above that the websites. Each column shows what loads the mods and which mods run there.](images/ecosystem.png)

In short:

- **TM Horizon** is the launcher on your desktop. **Horizon Client** is the menu inside the game. The launcher installs the client, but neither needs the other.
- What loads the mods depends on the game: the **Legacy Loader** (part of Horizon Client) in Original, Sunrise and Nations ESWC, **TMLoader** in Nations and United Forever.
- **OpenTMF** is not a mod. It is a client of its own that plays Nations and United Forever tracks with the files of your installed game. The plugins are built for it from the same source code; DLL mods for the original game do not run in it.
- **TM Vibrant Shaders** is the one part that exists on every side: as a mod, as plugins for Horizon Client and as a shader pack for OpenTMF.
- **100tmx.com** is the website of the 100% TMX project. Its servers and the bingo in the game belong to it.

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
| TM Horizon, the launcher | [tm-horizon](https://github.com/cheatoskar/tm-horizon) |
| Horizon Client with its plugins and the Legacy Loader | [horizon-client](https://github.com/cheatoskar/horizon-client) |
| Legacy Randomizer | [legacy-randomizer](https://github.com/cheatoskar/legacy-randomizer) |
| Legacy Essentials | [legacy-essentials](https://github.com/cheatoskar/legacy-essentials) |
| TM Vibrant Shaders, and its presets | [TM-Vibrant-Shaders](https://github.com/cheatoskar/TM-Vibrant-Shaders), [tmvs-presets](https://github.com/cheatoskar/tmvs-presets) |
| OpenTMF | [OpenTMF](https://github.com/cheatoskar/OpenTMF) |
| 100% TMX servers, and the older bingo mod | [100-TMX-Server](https://github.com/cheatoskar/100-TMX-Server), [100-TMX-Bingo-Plugin](https://github.com/cheatoskar/100-TMX-Bingo-Plugin) |
| Notes on how the games work, for mod developers | [trackmania-internals](https://github.com/cheatoskar/trackmania-internals) |

The picture is made from [design/ecosystem.html](design/ecosystem.html).
