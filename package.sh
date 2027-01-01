#!/usr/bin/env bash
# package.sh OUT_DIR: the release ZIP from the title that deploy.sh or rust-ps5/build.sh made, without any game file
set -euo pipefail
cd "$(dirname "$0")"; . ./env.sh; . ~/ps5sdk-ports/env.sh
id=PPSA99650 out=$(realpath "$1") title=rust-ps5/build/PPSA99650/dist/PPSA99650
work=$(mktemp -d -p "$out"); trap 'rm -rf "$work"' EXIT; t=$work/$id
mkdir -p "$t/assets" "$t/licenses/rust"
cp -a "$title"/{eboot.bin,sce_module,sce_sys} "$t/"
cat > "$t/assets/READ ME.txt" <<'T'
You don't need to put anything here. Start the app, and it offers to download the game.

To use files you downloaded yourself, copy these from NSMFSlightlyFixed-v1.1.1.zip into this folder:

  NSMFSlightlyFixed.exe
  custom_levels
  data

Where to get the ZIP and how to check it:
https://github.com/mshivam019/NSMF2012-PS5/blob/main/docs/SETUP.md
T
cp docs/LICENSES.md "$t/licenses/README.md"
cp LICENSE "$t/licenses/GPL-2.0.txt"; cp "$PS5_OPENGL_ROOT/LICENSE" "$t/licenses/GPL-3.0.txt"
cp -r "$PS5_OPENGL_ROOT/LICENSES" "$t/licenses/ps5-opengl"; cp "$PS5_OPENGL_ROOT/THIRD_PARTY_NOTICES.md" "$t/licenses/ps5-opengl/"
cp opengmk/gm8emulator/data/setup-font-LICENSE.txt "$t/licenses/Liberation-Sans-OFL-1.1.txt"
cp "$PS5_NATIVE_APP_TEMPLATE/NOTICE.md" "$t/licenses/app-template-NOTICE.md"
(cd opengmk && cargo metadata --format-version 1 --locked --no-default-features --filter-platform x86_64-unknown-freebsd --manifest-path gm8emulator/Cargo.toml) | python3 - "$t/licenses/rust" 3<&0 <<'P'
import json, os, pathlib, shutil, sys
meta = json.load(os.fdopen(3)); out = pathlib.Path(sys.argv[1]); lines = []
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if not p["source"]: continue
    lines.append(f'{p["name"]} {p["version"]}: {p["license"] or "see its files"} {p["repository"] or ""}')
    for f in pathlib.Path(p["manifest_path"]).parent.iterdir():
        if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")):
            shutil.copy(f, out / f'{p["name"]}-{p["version"]}-{f.name}')
(out / "LIST.txt").write_text("\n".join(lines) + "\n")
P
if find "$t" -type f \( -iname '*.exe' -o -iname '*.dll' -o -iname '*.mp3' -o -iname '*.ogg' -o -iname '*.wav' -o -iname '*.psf*' -o -iname '*.mfl' \) | grep .; then echo "game files in the package" >&2; exit 1; fi
rm -f "$out/$id.zip"; (cd "$work" && zip -qr -9 -X "$out/$id.zip" "$id"); (cd "$out" && sha256sum "$id.zip" | tee "$id.zip.sha256")
