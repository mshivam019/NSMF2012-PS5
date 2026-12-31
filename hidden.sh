#!/usr/bin/env bash
# hidden.sh CMD...: run on a hidden 1280x720 X screen :78 inside a headless compositor, screenshots to shots/
(sleep 1; Xwayland :78 -geometry 1280x720 -decorate 0 >/tmp/xw78.log 2>&1 || Xwayland :78 -geometry 1280x720 >/tmp/xw78.log 2>&1) &
for i in $(seq 40); do [ -S /tmp/.X11-unix/X78 ] && break; sleep .25; done; sleep 1
env -u WAYLAND_DISPLAY DISPLAY=:78 PULSE_SERVER=none "$@" >/tmp/hid.log 2>&1 &
for i in $(seq ${N:-12}); do sleep ${S:-8}; DISPLAY=:78 import -window root shots/${P:-s}$i.png; done
