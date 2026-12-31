# New Super Mario Forever 2012 for PS5

A native PS5 port of Softendo's 2012 fan game, built on [OpenGMK](https://github.com/OpenGMK/OpenGMK), an open-source engine for GameMaker 8 games.

**Status: in development.** The game runs on a PS5 with picture, music and controller. There is no download yet.

## Getting the game safely

No game files are included here. Get the game from **one place only**:

**[Slightly-Fixed Edition v1.1.1 on GitHub](https://github.com/CST1229/NSMF2012SlightlyFixed/releases/tag/v1.1.1)**, file `NSMFSlightlyFixed-v1.1.1.zip`

It is a fan-made repair of the original, with no installer and no toolbar. Check the file before you use it. Its SHA-256 must be:

```
27205401a6d5bdaf17ecde2c9fc75486da237d7e20474caac907fca553d8bb81
```

On Windows, run `certutil -hashfile NSMFSlightlyFixed-v1.1.1.zip SHA256`. On Linux, run `sha256sum NSMFSlightlyFixed-v1.1.1.zip`.

> [!WARNING]
> **Do not search for this game on download sites.** Fake Mario Forever installers have spread [malware that steals passwords and mines cryptocurrency](https://www.bleepingcomputer.com/news/security/trojanized-super-mario-game-used-to-install-windows-malware), and repacks such as "Super Mario Forever 2015" come with a toolbar. If the checksum does not match, delete the file.

The port will not need any Windows program to be run: it only reads the game's files.

## In this repository

| Path | Contents |
| --- | --- |
| `NOTES.md` | What the game is, why the original breaks, and what the port needs |
| `opengmk/` | The engine with the changes for this port, listed in `PS5-CHANGES.md` |
| `rust-ps5/` | Building Rust code as a PS5 title |
| `dump-tool/` | Lists the scripts, objects and rooms of a GameMaker 8 game |

## Credits

- Game: Softendo
- [Slightly-Fixed Edition](https://github.com/CST1229/NSMF2012SlightlyFixed): CST1229
- Engine: the [OpenGMK](https://github.com/OpenGMK/OpenGMK) contributors, with [Elrn3's additions](https://github.com/Elrn3/OpenGMK) for GameMaker 8.2

The port's code is under the GPL-2.0, like OpenGMK. This is an unofficial fan project. Mario belongs to Nintendo.
