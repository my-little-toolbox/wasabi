#!/bin/sh
# Seconde moitié de package.sh, lancée dans le conteneur : /src est le dépôt
# (lecture seule), /build le cache, /package la sortie.
set -eu

export HOME=/build CARGO_HOME=/build/cargo CARGO_TARGET_DIR=/build/target
cd /src
cargo build --release --locked
version=$(cargo pkgid --locked | sed 's/.*[#@]//')
arch=$(uname -m)

app=/build/AppDir
rm -rf "$app"
install -Dm755 -s "$CARGO_TARGET_DIR/release/wasabi" "$app/usr/bin/wasabi"
install -Dm755 packaging/linux/appimage/AppRun "$app/AppRun"
install -Dm644 assets/icons/app.svg "$app/usr/share/icons/hicolor/scalable/apps/wasabi.svg"
install -Dm644 packaging/linux/wasabi.metainfo.xml "$app/usr/share/metainfo/wasabi.metainfo.xml"
# Lanceur à la racine seulement : dans usr/share/applications, Wasabi se
# proposerait lui-même dans « Ouvrir avec ». Pas de TryExec : le programme
# n'est pas dans le PATH, les bureaux masqueraient le lanceur.
sed -e '/^#/d' -e '/^TryExec=/d' -e "\$aX-AppImage-Version=$version" \
    packaging/linux/wasabi.desktop >"$app/wasabi.desktop"
# Ce que cherchent les gestionnaires de fichiers et les outils AppImage.
ln -s usr/share/icons/hicolor/scalable/apps/wasabi.svg "$app/wasabi.svg"
rsvg-convert -w 256 -h 256 assets/icons/app.svg -o "$app/.DirIcon"
python3 packaging/notices.py "$app/usr/share/licenses/wasabi"

licenses=/src/packaging/linux/appimage/licenses

# licences PAQUET : copie les licences d'un paquet d'AlmaLinux, et arrête tout
# s'il n'y en a pas. Certains laissent la leur à un autre paquet des mêmes
# sources, ou la rangent dans la documentation. libxcb n'en a pas : son texte
# vient de ses sources.
licences() {
    dest="$app/usr/share/licenses/$1"
    case "$1" in
        libxkbcommon-x11) from=libxkbcommon ;;
        libX11-xcb) from=libX11-common ;;
        *) from=$1 ;;
    esac
    if [ -d "$licenses/$1" ]; then
        files=$(ls -d "$licenses/$1"/*)
    else
        files=$(rpm -q --licensefiles "$from")
        [ -n "$files" ] || files=$(rpm -q --docfiles "$from" | grep -E '/(COPYING|LICEN[CS]E)[^/]*$') || true
    fi
    found=
    for file in $files; do
        [ -f "$file" ] || continue
        install -Dm644 "$file" "$dest/${file##*/}"
        found=1
    done
    [ -n "$found" ] || { echo "Pas de licence trouvée pour le paquet $1 : voir licences dans $0" >&2; exit 1; }
}

# fallback GROUPE BIBLIOTHÈQUE... : bibliothèques chargées par winit et eframe
# (dlopen), utilisées seulement là où le système en manque une du groupe (voir
# AppRun). Les pilotes OpenGL, libX11 et libxcb sont toujours ceux du système.
fallback() {
    dir="$app/usr/lib/fallback/$1"
    shift
    mkdir -p "$dir"
    for lib in "$@"; do
        install -m755 "/usr/lib64/$lib" "$dir/"
        package=$(rpm -qf --qf '%{NAME}' "/usr/lib64/$lib")
        licences "$package"
    done
}
# Ensemble : libxkbcommon-x11 dépend de l'intérieur de la libxkbcommon de sa version.
fallback xkbcommon libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1
fallback x11-xcb libX11-xcb.so.1
fallback xcursor libXcursor.so.1
fallback xi libXi.so.6
fallback xrender libXrender.so.1
fallback xfixes libXfixes.so.3
fallback xrandr libXrandr.so.2

# Le runtime est statique : il contient d'autres projets. Sa version est dans le
# nom du dossier : une nouvelle arrête tout tant que ses licences manquent.
runtime_licenses="$licenses/runtime-$(cat /opt/appimage-runtime.version)"
[ -d "$runtime_licenses" ] || { echo "Pas de licences pour ce runtime AppImage : $runtime_licenses" >&2; exit 1; }
install -Dm644 -t "$app/usr/share/licenses/appimage-runtime" "$runtime_licenses"/*

# Une AppImage est le runtime suivi d'une image squashfs du dossier.
output="/package/wasabi-$version-linux-$arch.AppImage"
rm -f /build/app.squashfs
mksquashfs "$app" /build/app.squashfs -root-owned -noappend -comp zstd -no-progress -quiet
cat /opt/appimage-runtime /build/app.squashfs >"$output.part"
chmod 755 "$output.part"
mv -f "$output.part" "$output"
rm /build/app.squashfs
echo "Paquet : target/package/${output##*/}"
