#!/usr/bin/env bash
# deploy.sh: package the built engine with the local game files and put the new app on the PS5 (game must be closed)
set -euo pipefail
cd "$(dirname "$0")"; ID=PPSA99650; HOST=${PS5_HOST:?set it to the address of the PS5}
(cd rust-ps5 && ./build.sh "$OLDPWD/work/build/cargo/x86_64-ps5-freebsd/release/libgm8emulator.a" $ID "New Super Mario Forever" "$OLDPWD/work/art/icon0.png" "$OLDPWD/work/build/gamefiles" NSMFSlightlyFixed.exe) > work/build/title.log 2>&1 || { tail -20 work/build/title.log; exit 1; }
D=rust-ps5/build/$ID/dist/$ID; cp work/art/pic0.dds $D/sce_sys/pic0.dds; cp work/art/pic0.dds $D/sce_sys/pic1.dds; grep -E 'null imports' work/build/title.log
python3 - "$D/eboot.bin" $HOST $ID <<'P'
import ftplib, sys
f = ftplib.FTP(); f.connect(sys.argv[2], 2121, 15); f.login()
log = []; f.retrbinary("RETR /data/shadowmount/debug.log", log.append)
last = [x for x in b"".join(log).decode(errors="replace").splitlines() if "[GAME]" in x][-1]
if f"started: {sys.argv[3]}" in last: sys.exit("The game is running: close it first")
g = f"/mnt/ext1/etaHEN/games/{sys.argv[3]}/"
with open(sys.argv[1], "rb") as h: f.storbinary("STOR " + g + "eboot.bin.new", h)
for c in ("DELE " + g + "eboot.bin", "RNFR " + g + "eboot.bin.new", "RNTO " + g + "eboot.bin"): f.sendcmd(c)
print("installed")
P
