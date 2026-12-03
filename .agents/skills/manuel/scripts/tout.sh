#!/usr/bin/env bash
# Régénère toutes les captures du manuel dans manuel/images/ (≈ 5 minutes).
# Usage : .agents/skills/manuel/scripts/tout.sh [thème…]   (défaut : tous)
set -eu
HERE=$(realpath "$(dirname "$0")"); ROOT=$(realpath "$HERE/../../../..")
BASE=/tmp/wasabi-manuel; IMAGES=$ROOT/manuel/images
cd "$ROOT"; cargo build --quiet
mkdir -p "$IMAGES"
for theme in "${@:-clair sombre chicago95 ocean cde}"; do
  for t in $theme; do
    case $t in
      clair) id=light ;; sombre) id=dark ;;
      chicago95) id=chicago/95 ;; ocean) id=chicago/ocean ;; cde) id=cde/classic ;;
      *) id=$t ;;
    esac
    "$HERE/demo.sh" "$BASE" >/dev/null
    "$HERE/capture.sh" "$BASE" "$HERE/scenarios/$t.sh" "$BASE/alice" "$IMAGES" "$id"
  done
done
PLANCHE="$IMAGES/icones.png" cargo test --quiet planche -- --ignored >/dev/null
echo "→ icones.png"
# PNG 8 bits (256 couleurs, sans tramage) : trois fois plus légers pour
# GitHub et pour l'aide, qui les intègre au programme (build.rs).
IM=$(command -v magick || command -v convert)
for f in "$IMAGES"/*.png; do
  "$IM" "$f" -strip +dither -colors 256 -define png:compression-level=9 "PNG8:$f"
done
