# New Super Mario Forever 2012 for PS5 and Linux

A native PS5 port, also for Linux, of Softendo's 2012 fan game, built on [OpenGMK](https://github.com/OpenGMK/OpenGMK), an open-source engine for GameMaker 8 games.

Real widescreen, DualSense controls, and saves that also remember your language, checkpoint and power-up.

**[Download](https://github.com/mshivam019/NSMF2012-PS5/releases/latest)** · **[PS5 setup](docs/SETUP.md)** · **[Linux setup](docs/LINUX.md)** · [Building](docs/BUILDING.md)

## Status

The port works on a PS5 with firmware 9.00: picture, music, controller and saves. Level 1-1, the map and the menus have been played; later levels have not been tested. New in version 1.1.0, and not yet tried on a PS5: the app downloads the game by itself. The Linux version is new and has only been through automatic tests.

**Licences:** the PS5 app joins GPL-2.0-only and GPL-3.0-or-later code, which needs additional permission from the authors. They [have been asked](https://github.com/BlackBearRevived/ps5-opengl/issues/60) and have not answered yet. If they object, the download will be removed. See [docs/LICENSES.md](docs/LICENSES.md).

## Getting the game safely

No game files are included here. **On the PS5, the app downloads the game for you**: start it and press Cross. It uses the source below and checks the file.

To get the game yourself, use **one place only**:

**[Slightly-Fixed Edition v1.1.1 on GitHub](https://github.com/CST1229/NSMF2012SlightlyFixed/releases/tag/v1.1.1)**, file `NSMFSlightlyFixed-v1.1.1.zip`

It is a fan-made repair of the original, with no installer and no toolbar. Check the file before you use it. Its SHA-256 must be:

```
27205401a6d5bdaf17ecde2c9fc75486da237d7e20474caac907fca553d8bb81
```

On Windows, run `certutil -hashfile NSMFSlightlyFixed-v1.1.1.zip SHA256`. On Linux, run `sha256sum NSMFSlightlyFixed-v1.1.1.zip`.

> [!WARNING]
> **Do not search for this game on download sites.** Fake Mario Forever installers have spread [malware that steals passwords and mines cryptocurrency](https://www.bleepingcomputer.com/news/security/trojanized-super-mario-game-used-to-install-windows-malware), and repacks such as "Super Mario Forever 2015" come with a toolbar. If the checksum does not match, delete the file.

No Windows program has to be run: the port only reads the game's files.

## In this repository

| Path | Contents |
| --- | --- |
| `docs/` | Setup and build guides |
| `NOTES.md` | What the game is, why the original breaks, and what the port needs |
| `opengmk/` | The engine with the changes for this port, listed in `PS5-CHANGES.md` |
| `rust-ps5/` | Building Rust code as a PS5 title |
| `linux/` | Packaging the Linux version |
| `dump-tool/` | Lists the scripts, objects and rooms of a GameMaker 8 game |

## Credits

- Game: Softendo
- [Slightly-Fixed Edition](https://github.com/CST1229/NSMF2012SlightlyFixed): CST1229
- Engine: the [OpenGMK](https://github.com/OpenGMK/OpenGMK) contributors, with [Elrn3's additions](https://github.com/Elrn3/OpenGMK) for GameMaker 8.2
- PS5: [ps5-opengl](https://github.com/BlackBearRevived/ps5-opengl) and [ps5-native-app-boilerplate](https://github.com/BlackBearRevived/ps5-native-app-boilerplate) by BlackBearRevived and contributors, and the [PS5 Payload SDK](https://github.com/ps5-payload-dev/sdk)

The port's own code is under the GPL-2.0, like OpenGMK. This is an unofficial fan project. Mario belongs to Nintendo.
