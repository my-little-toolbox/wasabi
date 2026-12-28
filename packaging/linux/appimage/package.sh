#!/bin/sh
# Compile Wasabi et l'emballe dans
# target/package/wasabi-<version>-linux-<arch>.AppImage, pour l'architecture
# de cette machine. Il faut Docker, et rien d'autre (repris de Kernal Studio).
#
#   packaging/linux/appimage/package.sh
#
# Construire dans un conteneur donne le même fichier sur toute distribution, et
# un fichier qui tourne aussi sur des distributions plus anciennes que celle-ci
# (voir Dockerfile). Son cache est dans target/appimage.
set -eu

[ $# -eq 0 ] || { echo "Utilisation : $0" >&2; exit 2; }

packaging_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
root_dir=$(CDPATH= cd -- "$packaging_dir/../../.." && pwd)
command -v docker >/dev/null 2>&1 || { echo "Il faut Docker : commande docker introuvable." >&2; exit 1; }

image=wasabi-appimage
docker build -t "$image" "$packaging_dir"

# Créés ici, sinon Docker les créerait au nom de root.
mkdir -p "$root_dir/target/appimage" "$root_dir/target/package"
# Le conteneur n'a pas Git : lui donner le commit et l'étiquette (décision 0001).
WASABI_COMMIT=$(git -C "$root_dir" rev-parse --short=7 HEAD 2>/dev/null || true)
[ -n "${WASABI_TAG:-}" ] ||
    WASABI_TAG=$(git -C "$root_dir" describe --exact-match --tags HEAD 2>/dev/null || true)
docker run --rm --user "$(id -u):$(id -g)" \
    -v "$root_dir:/src:ro" \
    -v "$root_dir/target/appimage:/build" \
    -v "$root_dir/target/package:/package" \
    -e WASABI_COMMIT="$WASABI_COMMIT" -e WASABI_TAG="$WASABI_TAG" \
    "$image" /src/packaging/linux/appimage/build.sh
