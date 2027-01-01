# New Super Mario Forever 2012 (Softendo)

## What it is
A GameMaker 8.1 game. The "Super Mario Forever 2015" ZIP is the same game with a toolbar and launcher around it.
A fixed version with source exists: https://github.com/CST1229/NSMF2012SlightlyFixed (v1.1.1), continued in
https://github.com/zikthegreen/NSMF2012SlightlyFixedPlus.

## Why the original breaks
- `script_initialize_game` renames every graphics file, repairs its header, loads it, then writes random numbers over the
  header and renames it back. This happens at every start. One start changed about 376 files. Closing the game while it
  loads leaves files damaged for good. The fixed version removed this.
- Explosions and cannon smoke (`o_wystrzal_z_armaty`, `o_fajny_duzy_wybuch_1`, `o_fajny_duzy_wybuch_1_light`,
  `o_dymek_za_mario_armaty`, `o_duel_ball`, `o_duel_ball_life`) create a particle system and particle types that are never destroyed.
  Still in the fixed version (v1.1.1). Small, not measured.

## The port
- The engine runs the fixed edition unchanged; `gm8emulator/src/nsmf.rs` adds what is specific to this game. The original needs about 376 of its
  own files rewritten at every start, so the port uses the fixed edition.
- SDL2 provides the window, controller and sound on Linux and the PS5. Saves go to `/download0`.
- The console refuses `std::fs::copy` and listing `/download0`, so the save layer (`storage.rs`) uses neither.

## Installing on the console

If `assets/NSMFSlightlyFixed.exe` is missing, the title asks, downloads the release ZIP and unpacks it to `/download0/.game` (`setup.rs`,
`install.rs`).
- The ZIP stays in memory: nothing is written before the SHA-256 is right, and only the unpacked 107 MB need space. `downloadDataSize` has
  been 1024 MB since 1.0.0, so nothing changes for installed copies.
- `/download0/.game/.files` lists the files and is written last. Without it the game counts as not installed. The save layer finds names
  in any case with it, as the folder can't be listed.
- The setup gives its window to the game. ps5-opengl waits five seconds before it opens the display again.
- HTTPS is the console's own (`rust-ps5/title/https.c`): `libSceNet`, `libSceSsl` and `libSceHttp`, imported like any other module, since a
  title can't load them by path. The console's certificate list is not used once a loader has opened the title's sandbox (`0x8095f00c`), so the
  title brings the authorities that GitHub uses (`certificates.c`). The order of the calls and the sizes follow what has worked in other titles:
  [CURL.md](https://github.com/BlackBearRevived/ps5-native-app-boilerplate/blob/main/docs/CURL.md),
  [Alembic](https://github.com/fthdgn-gh/Alembic/blob/main/src/engine/https_ps5.cpp) (GitHub, from a title) and
  [photo-splat-vr](https://github.com/Papyszoo/photo-splat-vr/blob/main/platform/ps5/net/ps5_http_fetcher.cpp) (2.8 GB). None of them says it ran on 9.00.
- `cargo run --release --no-default-features --example ps5_start` does the same on a PC, with `curl` for the download.

## First console run (31 Dec 2026, PS5 9.00)
The Rust self-test (`rust-ps5/selftest`, title PPSA99710) ran for 20 seconds and closed cleanly. Working: SDL2 window and OpenGL 4.6 at
3840x2160 60 Hz, audio at 44100 Hz, controller, threads, thread-locals, time, writing and renaming files, panic messages.
Failing: `std::fs::copy` (EINVAL) and `std::fs::read_dir` on `/download0` (EPERM).

## Music in PlayStation formats

Five tracks are PSF files, which Windows plays through a Winamp plug-in. The engine plays a file with the same name plus
`.ogg` instead, for example `data/m/boss.psf.ogg`. Audacious (its OpenPSF plug-in with the FileWriter output) converts
four of them: `boss.psf`, `theeng.psf`, `bonus_toad_house_1.PSF` and `bonus_armaten_shooten.psf2`. It writes silence for
`bonus_toad_house_2.psf`, so that room uses the track of the first one.
