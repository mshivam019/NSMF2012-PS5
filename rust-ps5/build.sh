#!/usr/bin/env bash
# Makes a PS5 title folder from a Rust staticlib that defines
#   int gm8_run(const char *game_path, const char *save_dir, download *get);   (see title/main.c)
#
#   build.sh LIB.a PPSAnnnnn "Title name" ICON.png ASSETS_DIR GAME_FILE [HEAP_MIB]
#
# The assets go to /app0/assets; GAME_FILE is a path inside ASSETS_DIR, which can be empty. Saves and logs go to
# /download0. The folder is build/PPSAnnnnn/dist/PPSAnnnnn.
set -euo pipefail
(($# >= 6)) || { sed -n '2,9s/^# \{0,1\}//p' "$0" >&2; exit 2; }
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
lib=$(realpath "$1") id=$2 name=$3 icon=$(realpath "$4") assets=$(realpath "$5") game=$6 heap=${7:-1024}
[[ $id =~ ^PPSA[0-9]{5}$ ]] || { echo "bad title id: $id" >&2; exit 2; }
. ~/ps5sdk-ports/env.sh
gl=$PS5SDK_ROOT/gl-2160p120/sdk
sdl=$PS5_OPENGL_ROOT/build/soh-sdl-2160p120/sdk
out=$root/build/$id
rm -rf "$out"
mkdir -p "$out"/{src,vendor,.deps}
for directory in runtime sce_sys tooling tools .deps/native; do
    cp -a "$PS5_NATIVE_APP_TEMPLATE/$directory" "$out/$directory"
done
cp -a "$assets" "$out/assets"
cp "$root"/title/*.c "$out/src/"
cp "$PS5_OPENGL_ROOT/native-app/app_heap.c" "$out/src/"
cp "$out/tooling/native/ps5-pie.ld" "$out/tooling/native/ps5-pie-base.ld"
cp "$PS5_OPENGL_ROOT"/native-app/{ps5-pie.ld,app-symbols.map} "$out/tooling/native/"
sdk=$out/.deps/native/ps5-payload-sdk
cp "$gl"/lib/libSceAgc{,Driver}.so "$sdk/target/lib/"
# Modules the console does not load for a title: what binds to them is null at run time.
rm "$sdk"/target/lib/{libScePosixForWebKit,libkernel_sys,libkernel_web}.so

grep -v '^#' "$root/title/renames.txt" > "$out/renames.txt"
llvm-objcopy --redefine-syms="$out/renames.txt" "$lib" "$out/vendor/libgame.a"

magick "$icon" -resize 512x512! -alpha off PNG24:"$out/sce_sys/icon0.png"
rm -f "$out/sce_sys/snd0.at9"
python3 - "$out" "$id" "$name" "$game" "$heap" "$PS5_OPENGL_ROOT" <<'PY'
import json, pathlib, sys
out, title, name, game, heap, gl = sys.argv[1:]
out = pathlib.Path(out)

def replace(path, *pairs):
    text = (out / path).read_text()
    for old, new in pairs:
        if text.count(old) != 1:
            sys.exit(f"{path} changed: {old!r}")
        text = text.replace(old, new)
    (out / path).write_text(text)

param = json.loads(pathlib.Path(gl, "native-app/param.json").read_text())
param.update(titleId=title, conceptId=title[4:], downloadDataSize=1024, contentVersion="01.001.000",
             contentId=f"UP9000-{title}_00-{title}NATIVE1")
param["localizedParameters"][param["localizedParameters"]["defaultLanguage"]]["titleName"] = name
(out / "sce_sys/param.json").write_text(json.dumps(param, indent=2) + "\n")

replace("src/main.c", ("int gm8_run(", f'#define SAVE_DIR "/download0"\n#define GAME_PATH {json.dumps("/app0/assets/" + game, ensure_ascii=False)}\n\nint gm8_run('))
# The heap comes from direct memory: a title has little of the kind mmap gives.
replace("src/app_heap.c",
        ("#define PS5_OPENGL_HEAP_SIZE (128u * 1024u * 1024u)",
         f"#define PS5_OPENGL_HEAP_SIZE ((size_t){heap}u * 1024u * 1024u)"),
        ("static int ps5_heap_ready(void) {\n",
         "void *title_map_heap(size_t size);\n\nstatic int ps5_heap_ready(void) {\n"),
        ("mmap(NULL, PS5_OPENGL_HEAP_SIZE, PROT_READ | PROT_WRITE,\n"
         "                    MAP_PRIVATE | MAP_ANON, -1, 0);", "title_map_heap(PS5_OPENGL_HEAP_SIZE);"),
        ("if (base == MAP_FAILED) {", "if (base == NULL) {"))
replace("tooling/native/sce_module_writer.cpp",
        ("write_u64(result.data, result.heap_size, std::numeric_limits<std::uint64_t>::max());",
         "write_u64(result.data, result.heap_size, 0x10000000ULL);"))
wraps = "malloc calloc realloc free posix_memalign malloc_usable_size localeconv pthread_create"
replace("tools/build.sh",
        ('bash "$root/tools/setup-native-dependencies.sh" >/dev/null',
         'test -x "$root/.deps/native/ps5-payload-sdk/bin/prospero-lld"'),
        ('[[ -f $root/runtime/libc.prx ]] || bash "$root/tools/rebuild-libc.sh"',
         'test -f "$root/runtime/libc.prx"'),
        ("--eh-frame-hdr \\", "--eh-frame-hdr --error-limit=0 -Map=\"$build/link.map\" "
         + " ".join("--wrap=" + w for w in wraps.split()) + " \\"))
PY
{
    echo "SEARCH_DIR(\"$sdk/target/lib\")"
    echo "SEARCH_DIR(\"$gl/lib\")"
    echo "EXTERN(ps5_agc_gate2_run)"
    echo "GROUP ("
    printf '"%s"\n' "$out/vendor/libgame.a" "$sdl/lib/libSDL2.a" "$gl/lib/libPS5OpenGLCore33.a" \
        "$sdk"/target/lib/libSce{Pad,UserService,SystemService,AudioOut,VideoOut,Net,Ssl,Http}.so \
        "$sdk"/target/lib/{libunwind,libc++abi,libc++}.a "$PS5_COMPILER_RT"
    echo ")"
} > "$out/vendor/libtitle.a"

export PS5_PAYLOAD_SDK=$sdk APP_STATIC_ARCHIVES=vendor/libtitle.a CXX=/usr/bin/clang++
export APP_DEFINITIONS= APP_INCLUDE_PATHS= PACBREW_PACKAGES= PACBREW_INCLUDE_PATHS= \
    PACBREW_STATIC_ARCHIVES= APP_RUNTIME_MODULES=
(cd "$out" && bash tools/build.sh Folder)
python3 "$root/check-imports.py" "$out"
echo "title: $out/dist/$id"
