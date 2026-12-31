# Building

Tested on Linux only.

## On a PC, for testing

```
cd opengmk
cargo build --release -p gm8emulator --no-default-features --bin gm8run
target/release/gm8run path/to/NSMFSlightlyFixed.exe path/to/save-folder
```

This needs SDL2 and Rust. Version 1.77 was used; others are untested.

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

The title is in `rust-ps5/build/PPSA99650/dist/PPSA99650`. `rust-ps5/make-art.py` converts a picture to the background's format.

`package.sh OUT_DIR` makes the release ZIP from it, without game files.

A build links GPL-2.0-only with GPL-3.0-or-later code. Read [LICENSES.md](LICENSES.md) before you pass one on.
