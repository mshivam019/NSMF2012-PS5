# Building

Tested on Linux only.

## For Linux

```
cd opengmk
cargo build --release -p gm8emulator --no-default-features --bin gm8run
target/release/gm8run path/to/NSMFSlightlyFixed.exe path/to/save-folder
```

This needs SDL2 and Rust. Version 1.77 was used; others are untested. Without the two paths, it plays `game/NSMFSlightlyFixed.exe` next to the program and saves in `~/.local/share/nsmf2012`.

`linux/package.sh SDL2-2.32.10.tar.gz OUT_DIR` makes the release file, with [SDL2](https://github.com/libsdl-org/SDL/releases/tag/release-2.32.10) built in. Run it on Ubuntu 22.04, as the result needs the glibc of the system it was built on or a newer one. SDL2 needs the development packages of X11, Wayland, libxkbcommon, libdecor, EGL, udev, D-Bus, PulseAudio, PipeWire and ALSA for what it should support.

## For the PS5

You need:

- [ps5-opengl](https://github.com/BlackBearRevived/ps5-opengl) 0.3.0 with the patches in `rust-ps5/patches/`, built with its SDL2 for 2160p and 120 Hz
- [ps5-native-app-boilerplate](https://github.com/BlackBearRevived/ps5-native-app-boilerplate) with the PS5 Payload SDK
- Clang 18, and Rust 1.77 with its source (`rust-src`)

`rust-ps5/build.sh` and `rust-ps5/cargo-ps5.sh` read the paths of these from `~/ps5sdk-ports/env.sh`: `PS5SDK_ROOT`, `PS5_NATIVE_APP_TEMPLATE`, `PS5_PAYLOAD_SDK`, `PS5_OPENGL_ROOT` and `PS5_COMPILER_RT`.

```
cd opengmk
../rust-ps5/cargo-ps5.sh rustc --release -p gm8emulator --lib --crate-type staticlib --no-default-features
../rust-ps5/build.sh target/x86_64-ps5-freebsd/release/libgm8emulator.a PPSA99650 "New Super Mario Forever" ICON.png GAME_FOLDER NSMFSlightlyFixed.exe
```

`GAME_FOLDER` becomes the app's `assets` folder. It can be empty: the app then downloads the game.

The title is in `rust-ps5/build/PPSA99650/dist/PPSA99650`. `rust-ps5/make-art.py` converts a picture to the background's format.

`package.sh OUT_DIR` makes the release ZIP from it, without game files.

To try the setup screen on a PC:

```
cd opengmk
cargo run --release -p gm8emulator --no-default-features --example ps5_start -- NO_GAME_HERE/NSMFSlightlyFixed.exe SAVE_FOLDER
```

Z stands for Cross and X for Circle. This needs `curl`.

A build links GPL-2.0-only with GPL-3.0-or-later code. Read [LICENSES.md](LICENSES.md) before you pass one on.
