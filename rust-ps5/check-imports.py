#!/usr/bin/env python3
"""Refuses a linked title whose imports would be missing or null on the console.

check-imports.py TITLE_BUILD_DIR

Every import must come from a module a title loads. Imports that no other title built here
uses (known-imports.txt) are listed: the SDK's stubs name some functions the console lacks.
"""
import pathlib, re, subprocess, sys

out = pathlib.Path(sys.argv[1])
known = set((pathlib.Path(__file__).parent / "known-imports.txt").read_text().split())


def run(*args):
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout


def names(path, which):
    return {line.split()[-1].split("@")[0]: line.split()[-2]
            for line in run("llvm-nm", "-D", which, path).splitlines() if line.strip()}


elf = out / "build/llvm-pie.elf"
imports = names(elf, "--undefined-only")
modules = re.findall(r"NEEDED.*\[(.*)\]", run("llvm-readelf", "-d", elf))
exports = {}
for stub in (out / ".deps/native/ps5-payload-sdk/target/lib").glob("*.so"):
    soname = re.search(r"SONAME.*\[(.*)\]", run("llvm-readelf", "-d", stub))
    if soname and soname[1] in modules:
        exports[soname[1]] = set(names(stub, "--defined-only"))
missing = sorted(s for s in imports if not any(s in e for e in exports.values()))
allowed = r"libkernel|libSce(LibcInternal|Pad|UserService|SystemService|AudioOut|VideoOut|Agc|AgcDriver|Net|Ssl|Http)"
unloaded = [m for m in modules if not re.fullmatch(rf"({allowed})\.(so|prx|sprx)", m)]
print(f"imports: {len(imports)} from {', '.join(modules)}")
print("not used by an earlier title:", " ".join(sorted(set(imports) - known)) or "none")
if missing or unloaded:
    sys.exit(f"null at run time: {missing}; modules not loaded for a title: {unloaded}")
print("no undefined and no null imports")
