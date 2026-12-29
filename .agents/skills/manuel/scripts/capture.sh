#!/usr/bin/env bash
# Usage : capture.sh BASE scenario.sh dossier-à-ouvrir dossier-des-images [couleurs]
# Lance Wasabi sous Xvfb avec le dossier personnel de démonstration de
# demo.sh (HOME, configuration, cache et corbeille dans BASE), puis lit le
# scénario. Fonctions : click x y, rclick x y, dclick x y, move x y,
# drag x1 y1 x2 y2, key touches…, type texte, pause s, go chemin (barre
# d'adresse ; « ~ » accepté), shot nom (écran entier), shotwin nom titre
# (une fenêtre à part : Préférences, boîte de dialogue), crop,
# window titre (identifiant), $W (fenêtre principale), $OUT, $PALETTE (jeu
# de couleurs : son identifiant dans src/model/palette.rs).
set -u
BASE=$(realpath "$1"); SCENARIO=$(realpath "$2"); DIR=$3; mkdir -p "$4"; OUT=$(realpath "$4")
PALETTE=${5:-chicago-95}
ROOT=$(realpath "$(dirname "$0")/../../../..")
sed -i "s|^palette=.*|palette=$PALETTE|" "$BASE/config/wasabi/preferences.conf"
# rustup et cargo restent ceux de l'utilisateur (bouton « Lancer », Makefile).
export RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup} CARGO_HOME=${CARGO_HOME:-$HOME/.cargo}
export HOME=$BASE/alice XDG_CONFIG_HOME=$BASE/config \
  XDG_CACHE_HOME=$BASE/cache XDG_DATA_HOME=$BASE/alice/.local/share \
  XDG_DATA_DIRS=/nonexistent SHELL=/bin/bash \
  GTK_THEME=Adwaita LANG=fr_FR.UTF-8
# Comme lancé d'une AppImage : onglet « Système », boîte du premier lancement.
mkdir -p "$HOME/.local/bin"; touch "$HOME/.local/bin/wasabi.AppImage"
export APPDIR=$ROOT/target/debug APPIMAGE=$HOME/.local/bin/wasabi.AppImage
[ "$(basename "$SCENARIO")" = appimage.sh ] &&
  sed -i "s|^launcher_declined=.*|launcher_declined=false|" "$BASE/config/wasabi/preferences.conf"
unset XDG_CURRENT_DESKTOP DBUS_SESSION_BUS_ADDRESS
# Un écran libre, choisi par Xvfb : d'autres captures peuvent tourner.
Xvfb -displayfd 3 -screen 0 1000x650x24 3>"$BASE/display" >/dev/null 2>&1 & X=$!
for _ in $(seq 50); do [ -s "$BASE/display" ] && break; sleep 0.1; done
[ -s "$BASE/display" ] || { echo "Xvfb n'a pas démarré"; kill $X; exit 1; }
DISPLAY=:$(cat "$BASE/display"); export DISPLAY
(cd "$HOME" && exec "$ROOT/target/debug/wasabi" "$DIR") > "$BASE/run.log" 2>&1 & A=$!
trap 'kill $A 2>/dev/null; sleep 0.3; kill $X 2>/dev/null; wait 2>/dev/null' EXIT
sleep 4
W=$(xdotool search --name Wasabi | head -1)
[ -n "$W" ] || { echo "fenêtre introuvable"; cat "$BASE/run.log"; exit 1; }
xdotool windowfocus "$W"; sleep 0.5
move()   { xdotool mousemove "$1" "$2"; sleep 0.4; }
click()  { move "$1" "$2"; xdotool click 1; sleep 0.6; }
rclick() { move "$1" "$2"; xdotool click 3; sleep 0.6; }
dclick() { move "$1" "$2"; xdotool click --repeat 2 --delay 80 1; sleep 0.8; }
drag() {
  xdotool mousemove "$1" "$2"; sleep 0.3; xdotool mousedown 1; sleep 0.2
  xdotool mousemove $((($1 + $3) / 2)) $((($2 + $4) / 2)); sleep 0.2
  xdotool mousemove "$3" "$4"; sleep 0.5; xdotool mouseup 1; sleep 0.4
}
key()   { xdotool key --delay 120 "$@"; sleep 0.6; }
type()  { xdotool type --delay 40 "$1"; sleep 0.6; }
pause() { sleep "$1"; }
shot()  { sleep 1; import -window root "$OUT/$1.png"; echo "→ $1.png"; }
go() { click 500 97; key ctrl+a; type "$1"; key Return; sleep 1; move 995 600; }
# Recadre une capture : crop nom largeur hauteur [x y].
crop() { mogrify -crop "$2x$3+${4:-0}+${5:-0}" +repage "$OUT/$1.png"; }
# Fenêtre dont le titre commence par $1 (xdotool ne sait pas chercher l'UTF-8).
window() {
  local i
  for i in $(xdotool search --name ""); do
    [ "$i" != "$W" ] && case "$(xdotool getwindowname "$i" 2>/dev/null)" in "$1"*) echo "$i"; return ;; esac
  done
}
# Ferme (Échap) la fenêtre à part dont le titre commence par $1 : c'est elle
# qui a le clavier, à rendre ensuite à la fenêtre principale.
ferme() {
  local id; id=$(window "$1")
  [ -n "$id" ] && xdotool windowfocus "$id" || echo "fenêtre absente : $1"
  key Escape; xdotool windowfocus "$W"; sleep 0.5
}
shotwin() {
  sleep 1; local id; id=$(window "$2")
  [ -n "$id" ] && import -window "$id" "$OUT/$1.png" && echo "→ $1.png"
}
move 995 600
source "$SCENARIO"
