#!/usr/bin/env bash
# Usage : run.sh scenario.sh dossier-à-afficher dossier-de-sortie
set -u
SCENARIO=$(realpath "$1"); DIR=$(realpath "$2"); mkdir -p "$3"; OUT=$(realpath "$3")
ROOT=$(realpath "$(dirname "$0")/../../../..")
export DISPLAY=:${XNUM:-99} XDG_CONFIG_HOME="$OUT/config" XDG_CACHE_HOME="$OUT/cache"
Xvfb "$DISPLAY" -screen 0 1000x650x24 >/dev/null 2>&1 & X=$!
sleep 1
"$ROOT/target/debug/wasabi" "$DIR" > "$OUT/run.log" 2>&1 & A=$!
trap 'kill $A $X 2>/dev/null; wait 2>/dev/null' EXIT
sleep 4
W=$(xdotool search --name Wasabi | head -1)
[ -n "$W" ] || { echo "fenêtre introuvable"; cat "$OUT/run.log"; exit 1; }
xdotool windowfocus "$W"; sleep 0.5
click() { xdotool mousemove "$1" "$2"; sleep 0.3; xdotool click 1; sleep 0.5; }
drag() {
  xdotool mousemove "$1" "$2"; sleep 0.3; xdotool mousedown 1; sleep 0.2
  xdotool mousemove $((($1 + $3) / 2)) $((($2 + $4) / 2)); sleep 0.2
  xdotool mousemove "$3" "$4"; sleep 0.5; xdotool mouseup 1; sleep 0.4
}
shot() { sleep 1; import -window root "$OUT/$1.png"; }
source "$SCENARIO"
