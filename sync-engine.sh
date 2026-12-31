#!/usr/bin/env bash
# sync-engine.sh: copy the committed state of the local engine checkout (branch ps5) to opengmk/ in this repository
set -euo pipefail
cd "$(dirname "$0")"
rm -rf opengmk && mkdir opengmk && git -C engine archive ps5 | tar x -C opengmk
{ echo "Base: https://github.com/Elrn3/OpenGMK (branch iwannaopen, $(git -C engine rev-parse --short elrn3/iwannaopen))"
  echo "Changes since then, newest first:"; git -C engine log --no-merges --format='- %s' elrn3/iwannaopen..ps5; } > opengmk/PS5-CHANGES.md
