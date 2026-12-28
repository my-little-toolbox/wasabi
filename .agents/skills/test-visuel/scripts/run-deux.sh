#!/usr/bin/env bash
# Deux instances côte à côte : run-deux.sh scenario dossier-gauche dossier-droite sortie
set -u
SCENARIO=$(realpath "$1"); L=$(realpath "$2"); R=$(realpath "$3"); mkdir -p "$4"; OUT=$(realpath "$4")
ROOT=$(realpath "$(dirname "$0")/../../../..")
BIN=${BIN:-$ROOT/target/debug/wasabi}
export DISPLAY=:${XNUM:-98}
Xvfb "$DISPLAY" -screen 0 2010x650x24 >/dev/null 2>&1 & X=$!
sleep 1
for side in gauche droite; do mkdir -p "$OUT/$side/config/wasabi"; echo palette=chicago-95 > "$OUT/$side/config/wasabi/preferences.conf"; done
XDG_CONFIG_HOME="$OUT/gauche/config" XDG_CACHE_HOME="$OUT/gauche/cache" XDG_DATA_HOME="$OUT/gauche/data" "$BIN" "$L" > "$OUT/gauche.log" 2>&1 & A=$!
sleep 3
WL=$(xdotool search --name Wasabi | head -1)
XDG_CONFIG_HOME="$OUT/droite/config" XDG_CACHE_HOME="$OUT/droite/cache" XDG_DATA_HOME="$OUT/droite/data" "$BIN" "$R" > "$OUT/droite.log" 2>&1 & B=$!
sleep 3
WR=$(xdotool search --name Wasabi | grep -v "^$WL$" | head -1)
xdotool windowmove "$WR" 1010 0; sleep 1
trap 'kill $A $B $X 2>/dev/null; wait 2>/dev/null' EXIT
shot() { sleep 0.8; import -window root "$OUT/$1.png"; }
glisse() { # x1 y1 x2 y2
  xdotool mousemove "$1" "$2"; sleep 0.3; xdotool mousedown 1; sleep 0.3
  for f in 1 2 3 4 5 6 7 8 9 10; do
    xdotool mousemove $(( $1 + ($3 - $1) * f / 10 )) $(( $2 + ($4 - $2) * f / 10 )); sleep 0.12
  done
  sleep 0.6
}
lache() { xdotool mouseup 1; sleep 1.5; }
source "$SCENARIO"
