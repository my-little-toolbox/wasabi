#!/bin/sh
# Installe (ou désinstalle) Wasabi : programme, lanceur .desktop, icône et
# métadonnées AppStream, selon les emplacements freedesktop.
#
#   packaging/linux/install.sh                    # dans ~/.local (sans sudo)
#   sudo packaging/linux/install.sh               # dans /usr/local
#   packaging/linux/install.sh --prefix /opt/wasabi
#   packaging/linux/install.sh --uninstall        # retire ces fichiers, et eux seuls
#
# DESTDIR (variable d'environnement) est respecté, pour les créateurs de paquets.
set -eu

usage() {
    cat <<'EOF'
Utilisation : install.sh [--prefix DOSSIER] [--no-build] [--uninstall]

  --prefix DOSSIER  emplacement d'installation
                    (défaut : ~/.local, ou /usr/local en root)
  --no-build        ne pas compiler : utiliser target/release/wasabi existant
  --uninstall       retirer les fichiers installés par ce script
EOF
}

root_dir=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
packaging_dir="$root_dir/packaging/linux"

if [ "$(id -u)" -eq 0 ]; then
    prefix=/usr/local
    # Compiler en root laisserait dans target/ des fichiers appartenant à root.
    build=no
else
    prefix="$HOME/.local"
    build=yes
fi
action=install

while [ $# -gt 0 ]; do
    case "$1" in
        --prefix)
            [ $# -ge 2 ] || { usage >&2; exit 2; }
            prefix=$2
            shift 2
            ;;
        --prefix=*)
            prefix=${1#--prefix=}
            shift
            ;;
        --no-build) build=no; shift ;;
        --uninstall) action=uninstall; shift ;;
        -h | --help) usage; exit 0 ;;
        *) usage >&2; exit 2 ;;
    esac
done

case "$prefix" in
    /*) ;;
    *) echo "Le préfixe doit être un chemin absolu : $prefix" >&2; exit 2 ;;
esac
# Ces caractères demanderaient un échappement dans le .desktop et dans sed.
case "$prefix" in
    *[\"\`\$\\\|\&]*)
        echo "Caractère non pris en charge dans le préfixe : $prefix" >&2
        exit 2
        ;;
esac

destdir=${DESTDIR:-}
bin_file="$prefix/bin/wasabi"
data_dir="$prefix/share"
desktop_file="$data_dir/applications/wasabi.desktop"
icon_file="$data_dir/icons/hicolor/scalable/apps/wasabi.svg"
metainfo_file="$data_dir/metainfo/wasabi.metainfo.xml"

# Prévient le bureau des changements ; sans ces outils, il les verra plus tard.
refresh_caches() {
    [ -z "$destdir" ] || return 0
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q "$data_dir/applications" 2>/dev/null || true
    fi
    # Un icon-theme.cache existant (souvent laissé par une autre application
    # dans ~/.local, sans index.theme) masque toute icône qu'il ne connaît pas :
    # il faut le régénérer. Sans cache ni index.theme, il n'y a rien à faire.
    hicolor="$data_dir/icons/hicolor"
    if [ -f "$hicolor/icon-theme.cache" ] || [ -f "$hicolor/index.theme" ]; then
        if command -v gtk-update-icon-cache >/dev/null 2>&1; then
            gtk-update-icon-cache -q -f -t "$hicolor" 2>/dev/null || true
        fi
        # GTK juge le cache à jour d'après la date du dossier du thème.
        touch "$hicolor" 2>/dev/null || true
    fi
}

if [ "$action" = uninstall ]; then
    for file in "$bin_file" "$desktop_file" "$icon_file" "$metainfo_file"; do
        if [ -e "$destdir$file" ]; then
            rm -f -- "$destdir$file"
            echo "Retiré : $destdir$file"
        fi
    done
    refresh_caches
    echo "Wasabi est désinstallé de $prefix (les préférences sont conservées)."
    exit 0
fi

binary="$root_dir/target/release/wasabi"
if [ "$build" = yes ]; then
    echo "Compilation (cargo build --release --locked)…"
    (cd "$root_dir" && cargo build --release --locked)
fi
if [ ! -x "$binary" ]; then
    echo "Programme introuvable : $binary" >&2
    echo "Compilez d'abord, sans sudo : cargo build --release --locked" >&2
    exit 1
fi

install -Dm755 "$binary" "$destdir$bin_file"
install -Dm644 "$root_dir/assets/icons/app.svg" "$destdir$icon_file"
install -Dm644 "$packaging_dir/wasabi.metainfo.xml" "$destdir$metainfo_file"

# Chemin complet dans le lanceur : ~/.local/bin n'est pas toujours dans le PATH
# de la session graphique.
mkdir -p "$destdir$data_dir/applications"
sed -e "s|^TryExec=.*|TryExec=$bin_file|" \
    -e "s|^Exec=wasabi |Exec=\"$bin_file\" |" \
    "$packaging_dir/wasabi.desktop" >"$destdir$desktop_file"
chmod 644 "$destdir$desktop_file"

refresh_caches

echo "Wasabi est installé :"
echo "  $destdir$bin_file"
echo "  $destdir$desktop_file"
echo "  $destdir$icon_file"
echo "  $destdir$metainfo_file"
