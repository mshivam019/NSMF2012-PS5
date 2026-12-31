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

## PS5
- OpenGMK (Rust, GPL-2.0) runs the original to the language screen on Linux with `patches/opengmk-silent-sxms.patch`.
  It needs OpenGL 3.3, which the PS5 OpenGL SDK in ~/ps5sdk-ports offers. Gameplay has not been tested.
- To write: a PS5 window, controller and OpenGL layer in place of `ramen`/GLX; about 25 SXMS sound functions (MP3, OGG, WAV);
  the fixes above for the original game, because the fixed version needs the GameMaker 8.2 extension; saves in a writable folder.
- Known problem from OpenGMK issue 161: some graphics are misaligned.

## Scripts
- `run-game.sh`: starts the fixed game with Wine, without internet or access to other files.
- `hidden.sh`: runs a program on a hidden screen and takes screenshots.
- `dump-tool`: extracts the scripts, objects and rooms of a GameMaker 8 game.

## First console run (31 Dec 2026, PS5 9.00)
The Rust self-test (`rust-ps5/selftest`, title PPSA99710) ran for 20 seconds and closed cleanly. Working: SDL2 window and OpenGL 4.6 at
3840x2160 60 Hz, audio at 44100 Hz, controller, threads, thread-locals, time, writing and renaming files, panic messages.
Failing: `std::fs::copy` (EINVAL) and `std::fs::read_dir` on `/download0` (EPERM).

## Music in PlayStation formats

Five tracks are PSF files, which Windows plays through a Winamp plug-in. The engine plays a file with the same name plus
`.ogg` instead, for example `data/m/boss.psf.ogg`. Audacious (its OpenPSF plug-in with the FileWriter output) converts
four of them: `boss.psf`, `theeng.psf`, `bonus_toad_house_1.PSF` and `bonus_armaten_shooten.psf2`. It writes silence for
`bonus_toad_house_2.psf`, so that room uses the track of the first one.
