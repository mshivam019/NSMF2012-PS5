#!/usr/bin/env bash
cd ~/Projects/mario-lost/${2:-run-orig}; exec bwrap --dev-bind / / --unshare-net --die-with-parent ../ref/OpenGMK/target/release/gm8emulator "$1"
