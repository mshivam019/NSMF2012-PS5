"""licenses.py OUT_DIR < cargo metadata: copies the licences of the Rust crates in a build"""

import json, pathlib, shutil, sys
meta = json.load(sys.stdin); out = pathlib.Path(sys.argv[1]); lines = []
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if not p["source"]: continue
    lines.append(f'{p["name"]} {p["version"]}: {p["license"] or "see its files"} {p["repository"] or ""}')
    for f in pathlib.Path(p["manifest_path"]).parent.iterdir():
        if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")):
            shutil.copy(f, out / f'{p["name"]}-{p["version"]}-{f.name}')
(out / "LIST.txt").write_text("\n".join(lines) + "\n")
