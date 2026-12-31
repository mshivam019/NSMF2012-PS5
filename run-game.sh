#!/usr/bin/env bash
# Starts the fixed game in its own Wine folder, without internet or access to your files.
G="$HOME/Downloads/games/New Super Mario Forever 2012 (Slightly-Fixed)"; W="$HOME/.local/share/nsmf-wine"; mkdir -p "$W"
exec bwrap --dev-bind / / --tmpfs "$HOME" --bind "$W" "$W" --bind "$G" "$G" --unshare-net --die-with-parent --chdir "$G" \
  env WINEPREFIX="$W" WINEDEBUG=${WINEDEBUG:--all} WINEDLLOVERRIDES="mscoree,mshtml=;winemenubuilder.exe=d" wine "${1:-NSMFSlightlyFixed.exe}"
