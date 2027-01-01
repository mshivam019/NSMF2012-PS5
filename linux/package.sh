#!/usr/bin/env bash
# package.sh SDL2_SOURCE.tar.gz OUT_DIR: builds the engine for Linux with SDL2 inside and packs it, without any game file.
# The result needs the glibc of the system it's built on or a newer one. Releases are built on Ubuntu 22.04.
set -euo pipefail
sdl=$(realpath "$1") out=$(realpath "$2"); cd "$(dirname "$0")/.."; . ./env.sh
name=NSMF2012-linux-x86_64 build=$PWD/target/linux engine=${ENGINE:-$PWD/opengmk}
mkdir -p "$build"
if [ ! -e "$build/sdl/lib/libSDL2.a" ]; then
    rm -rf "$build/sdl-src"; mkdir "$build/sdl-src"; tar xzf "$sdl" -C "$build/sdl-src" --strip-components 1
    # X11, Wayland, PulseAudio, PipeWire and ALSA are loaded when the program runs, if they are there
    (cd "$build/sdl-src" && CFLAGS="-O3 -ffile-prefix-map=$build/sdl-src=SDL2" ./configure --prefix="$build/sdl" --disable-shared --enable-static --disable-rpath > configure.log && make -j"$(nproc)" > make.log 2>&1 && make install > /dev/null)
fi
# build.rs asks for SDL2; this folder only has the static one.
export RUSTFLAGS="-L native=$build/sdl/lib -C strip=symbols --remap-path-prefix $engine=engine --remap-path-prefix ${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix $build=build"
(cd "$engine" && cargo build --release --locked -p gm8emulator --no-default-features --bin gm8run --target-dir "$build/cargo")

work=$(mktemp -d -p "$build"); trap 'rm -rf "$work"' EXIT; t=$work/$name
mkdir -p "$t/game" "$t/licenses/rust"
install -m 755 "$build/cargo/release/gm8run" "$t/new-super-mario-forever"
cp linux/README.txt "$t/"
cat > "$t/game/PUT THE GAME FILES HERE.txt" <<'T'
The game is not included. Copy these from NSMFSlightlyFixed-v1.1.1.zip into this folder:

  NSMFSlightlyFixed.exe
  custom_levels
  data

Where to get the ZIP and how to check it:
https://github.com/mshivam019/NSMF2012-PS5/blob/main/docs/LINUX.md
T
cp LICENSE "$t/licenses/GPL-2.0.txt"; cp "$build/sdl-src/LICENSE.txt" "$t/licenses/SDL2.txt"
(cd "$engine" && cargo metadata --format-version 1 --locked --no-default-features --filter-platform x86_64-unknown-linux-gnu --manifest-path gm8emulator/Cargo.toml) | python3 linux/licenses.py "$t/licenses/rust"
if find "$t" -type f \( -iname '*.exe' -o -iname '*.dll' -o -iname '*.mp3' -o -iname '*.ogg' -o -iname '*.wav' -o -iname '*.psf*' -o -iname '*.mfl' \) | grep .; then echo "game files in the package" >&2; exit 1; fi
tar czf "$out/$name.tar.gz" --owner=0 --group=0 -C "$work" "$name"
(cd "$out" && sha256sum "$name.tar.gz" | tee "$name.tar.gz.sha256")
