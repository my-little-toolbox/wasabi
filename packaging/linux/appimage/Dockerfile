# Environnement de construction de l'AppImage, utilisé par
# packaging/linux/appimage/package.sh (repris de Kernal Studio).
#
# Un programme tourne avec la glibc avec laquelle il a été lié ou une plus
# récente : AlmaLinux 9 (glibc 2.34) couvre RHEL 9, Debian 12, Ubuntu 22.04 et
# tout ce qui suit.
FROM almalinux:9

# Rust vient des paquets signés de la distribution, qui suivent les versions
# stables (1.97 au 21/12/2026 ; Cargo.toml demande 1.95). librsvg2-tools :
# icône PNG (.DirIcon) tirée du SVG. Les bibliothèques des dernières lignes
# sont celles de secours de l'AppImage (build.sh).
RUN dnf install -y --setopt=install_weak_deps=False \
        cargo rust rust-src gcc gcc-c++ make cmake pkgconf-pkg-config python3 squashfs-tools librsvg2-tools \
        libxkbcommon libxkbcommon-x11 libxcb \
        libX11-xcb libXcursor libXi libXrender libXfixes libXrandr fontconfig \
    && dnf clean all

# Programme placé en tête de l'AppImage, qui la monte. Il est statique : pas
# besoin de libfuse2, que les distributions récentes n'installent plus. Les
# licences de ce qu'il contient sont dans licenses/runtime-<version> : à
# vérifier à chaque nouvelle version.
ARG RUNTIME_VERSION=20251108
RUN set -eu; \
    arch=$(uname -m); \
    case "$arch" in \
        x86_64) sum=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;; \
        aarch64) sum=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;; \
        *) echo "Architecture non prise en charge : $arch" >&2; exit 1 ;; \
    esac; \
    curl -fsSL -o /opt/appimage-runtime \
        "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME_VERSION/runtime-$arch"; \
    echo "$sum  /opt/appimage-runtime" | sha256sum -c -; \
    echo "$RUNTIME_VERSION" >/opt/appimage-runtime.version
