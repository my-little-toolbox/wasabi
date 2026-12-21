#!/bin/sh
# Compile Wasabi et l'emballe dans
# target/package/wasabi-<version>-linux-<arch>.AppImage, pour l'architecture
# de cette machine. Il faut Docker, et rien d'autre (repris de Kernal Studio).
#
#   packaging/linux/appimage/package.sh
#
# Les dépôts voisins ../tartan et ../cracotte (dépendances par chemin) sont
# montés en lecture seule ; les thèmes de tartan sont livrés dans l'AppImage.
#
# Construire dans un conteneur donne le même fichier sur toute distribution, et
# un fichier qui tourne aussi sur des distributions plus anciennes que celle-ci
# (voir Dockerfile). Son cache est dans target/appimage.
set -eu

[ $# -eq 0 ] || { echo "Utilisation : $0" >&2; exit 2; }

packaging_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
root_dir=$(CDPATH= cd -- "$packaging_dir/../../.." && pwd)
for repo in tartan cracotte; do
    [ -f "$root_dir/../$repo/Cargo.toml" ] || {
        echo "Dépôt $repo introuvable : il doit être à côté de Wasabi ($root_dir/../$repo)." >&2
        exit 1
    }
done
command -v docker >/dev/null 2>&1 || { echo "Il faut Docker : commande docker introuvable." >&2; exit 1; }

image=wasabi-appimage
docker build -t "$image" "$packaging_dir"

# Créés ici, sinon Docker les créerait au nom de root.
mkdir -p "$root_dir/target/appimage" "$root_dir/target/package"
docker run --rm --user "$(id -u):$(id -g)" \
    -v "$root_dir:/src/wasabi:ro" \
    -v "$(CDPATH= cd -- "$root_dir/../tartan" && pwd):/src/tartan:ro" \
    -v "$(CDPATH= cd -- "$root_dir/../cracotte" && pwd):/src/cracotte:ro" \
    -v "$root_dir/target/appimage:/build" \
    -v "$root_dir/target/package:/package" \
    "$image" /src/wasabi/packaging/linux/appimage/build.sh
