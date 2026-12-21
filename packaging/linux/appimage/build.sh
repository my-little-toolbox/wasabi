#!/bin/sh
# Seconde moitié de package.sh, lancée dans le conteneur : /src/wasabi,
# /src/tartan et /src/cracotte sont les dépôts (lecture seule), /build le
# cache, /package la sortie.
set -eu

export HOME=/build CARGO_HOME=/build/cargo CARGO_TARGET_DIR=/build/target
cd /src/wasabi
cargo build --release --locked
version=$(cargo pkgid --locked | sed 's/.*[#@]//')
arch=$(uname -m)

app=/build/AppDir
rm -rf "$app"
install -Dm755 -s "$CARGO_TARGET_DIR/release/wasabi" "$app/usr/bin/wasabi"
install -Dm755 packaging/linux/appimage/AppRun "$app/AppRun"
install -Dm644 assets/icons/app.svg "$app/usr/share/icons/hicolor/scalable/apps/wasabi.svg"
install -Dm644 packaging/linux/wasabi.metainfo.xml "$app/usr/share/metainfo/wasabi.metainfo.xml"
# Thèmes tartan livrés (Chicago 95, CDE), trouvés par XDG_DATA_DIRS (AppRun).
for sheet in /src/tartan/themes/*/*.css; do
    family=$(basename -- "$(dirname -- "$sheet")")
    install -Dm644 "$sheet" "$app/usr/share/tartan/$family/${sheet##*/}"
done
# Lanceur à la racine seulement (voir AppRun). Pas de TryExec : le programme
# n'est pas dans le PATH, les bureaux masqueraient le lanceur.
sed -e '/^#/d' -e '/^TryExec=/d' -e "\$aX-AppImage-Version=$version" \
    packaging/linux/wasabi.desktop >"$app/wasabi.desktop"
# Ce que cherchent les gestionnaires de fichiers et les outils AppImage.
ln -s usr/share/icons/hicolor/scalable/apps/wasabi.svg "$app/wasabi.svg"
rsvg-convert -w 256 -h 256 assets/icons/app.svg -o "$app/.DirIcon"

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
        rpm -q --licensefiles "$package" | while read -r file; do
            [ ! -f "$file" ] || install -Dm644 "$file" "$app/usr/share/licenses/$package/${file##*/}"
        done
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

# Une AppImage est le runtime suivi d'une image squashfs du dossier.
output="/package/wasabi-$version-linux-$arch.AppImage"
rm -f /build/app.squashfs
mksquashfs "$app" /build/app.squashfs -root-owned -noappend -comp zstd -no-progress -quiet
cat /opt/appimage-runtime /build/app.squashfs >"$output.part"
chmod 755 "$output.part"
mv -f "$output.part" "$output"
rm /build/app.squashfs
echo "Paquet : target/package/${output##*/}"
