#!/usr/bin/env bash
# Régénère toutes les captures du manuel dans manuel/images/ (≈ 1 min 30).
# Usage : .agents/skills/manuel/scripts/tout.sh [scénario ou jeu de couleurs…]   (défaut : tous)
set -eu
HERE=$(realpath "$(dirname "$0")"); ROOT=$(realpath "$HERE/../../../..")
BASE=/tmp/wasabi-manuel; IMAGES=$ROOT/manuel/images
cd "$ROOT"
# « À propos » montre la version telle que publiée, pas X.Y.Z-dev+commit.
WASABI_TAG=v$(python3 packaging/release.py version) cargo build --quiet
mkdir -p "$IMAGES"
# Les scénarios sont indépendants : chacun sa démo et son écran, en parallèle.
jobs=()
for s in ${@:-fenetre menus boites outils appimage xfce-plus millennium wheat dusk-blue underwater}; do
  # Un scénario, ou un jeu de couleurs : une capture de la fenêtre avec.
  scenario=$HERE/scenarios/$s.sh id=chicago-95
  [ -f "$scenario" ] || { scenario=$HERE/scenarios/couleurs.sh; id=$s; }
  (
    "$HERE/demo.sh" "$BASE/$s" >/dev/null
    "$HERE/capture.sh" "$BASE/$s" "$scenario" "$BASE/$s/alice" "$IMAGES" "$id"
  ) & jobs+=($!)
done
for job in "${jobs[@]}"; do wait "$job"; done
PLANCHE="$IMAGES/icones.png" cargo test --quiet planche -- --ignored >/dev/null
echo "→ icones.png"
# PNG 8 bits (256 couleurs, sans tramage) : trois fois plus légers pour
# GitHub et pour l'aide, qui les intègre au programme (build.rs).
IM=$(command -v magick || command -v convert)
for f in "$IMAGES"/*.png; do
  "$IM" "$f" -strip +dither -colors 256 -define png:compression-level=9 "PNG8:$f"
done
