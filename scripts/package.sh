#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

APP_VERSION="0.2.0"
VERSION="0.2.0+beta.2"
ARCH="amd64"
PKG_NAME="omendeck-linux_${VERSION}_${ARCH}"
STAGE_DIR="$ROOT_DIR/dist/$PKG_NAME"

for req in cargo dpkg-deb sha256sum md5sum du strip gzip; do
    if ! command -v "$req" >/dev/null 2>&1; then
        echo "error: required tool '$req' not found (run on Ubuntu 24.04)." >&2
        exit 1
    fi
done

if ! pkg-config --exists gtk4 libadwaita-1; then
    echo "error: libgtk-4-dev and libadwaita-1-dev are required to package the GUI." >&2
    exit 1
fi

echo "[package] Building release binaries..."
cargo build --release --locked -p omendeck-cli -p omendeck-privileged-helper -p omendeck-ui

rm -rf "$STAGE_DIR"
mkdir -p \
    "$STAGE_DIR/DEBIAN" \
    "$STAGE_DIR/usr/bin" \
    "$STAGE_DIR/usr/libexec" \
    "$STAGE_DIR/usr/share/doc/omendeck-linux" \
    "$STAGE_DIR/usr/share/man/man1" \
    "$STAGE_DIR/usr/share/polkit-1/actions" \
    "$STAGE_DIR/usr/lib/systemd/system" \
    "$STAGE_DIR/usr/share/applications" \
    "$STAGE_DIR/usr/share/metainfo" \
    "$STAGE_DIR/usr/share/icons/hicolor/scalable/apps"

install -m 0644 packaging/deb/control "$STAGE_DIR/DEBIAN/control"
install -m 0755 packaging/deb/preinst "$STAGE_DIR/DEBIAN/preinst"
install -m 0755 packaging/deb/postinst "$STAGE_DIR/DEBIAN/postinst"
install -m 0755 packaging/deb/prerm "$STAGE_DIR/DEBIAN/prerm"

install -m 0755 target/release/omendeck-linux "$STAGE_DIR/usr/bin/omendeck-linux"
install -m 0755 target/release/omendeck-linux-gui "$STAGE_DIR/usr/bin/omendeck-linux-gui"
install -m 0755 target/release/omendeck-privileged-helper "$STAGE_DIR/usr/libexec/omendeck-privileged-helper"
strip --strip-unneeded \
    "$STAGE_DIR/usr/bin/omendeck-linux" \
    "$STAGE_DIR/usr/bin/omendeck-linux-gui" \
    "$STAGE_DIR/usr/libexec/omendeck-privileged-helper"

install -m 0644 LICENSE "$STAGE_DIR/usr/share/doc/omendeck-linux/copyright"
gzip -9n -c packaging/deb/changelog > "$STAGE_DIR/usr/share/doc/omendeck-linux/changelog.gz"
chmod 0644 "$STAGE_DIR/usr/share/doc/omendeck-linux/changelog.gz"

gzip -9n -c packaging/man/omendeck-linux.1 > "$STAGE_DIR/usr/share/man/man1/omendeck-linux.1.gz"
gzip -9n -c packaging/man/omendeck-linux-gui.1 > "$STAGE_DIR/usr/share/man/man1/omendeck-linux-gui.1.gz"
chmod 0644 "$STAGE_DIR/usr/share/man/man1/"*.gz

install -m 0644 packaging/polkit/org.raidodex.omendeck.policy "$STAGE_DIR/usr/share/polkit-1/actions/"
install -m 0644 packaging/systemd/omendeck-helper.service "$STAGE_DIR/usr/lib/systemd/system/"
install -m 0644 packaging/deb/io.github.raidodex.OmenDeckLinux.desktop "$STAGE_DIR/usr/share/applications/"
install -m 0644 packaging/appstream/io.github.raidodex.OmenDeckLinux.metainfo.xml "$STAGE_DIR/usr/share/metainfo/"
install -m 0644 assets/icons/io.github.raidodex.OmenDeckLinux.svg "$STAGE_DIR/usr/share/icons/hicolor/scalable/apps/"

# Populate Installed-Size in staged control file only (keeps source control file clean).
INSTALLED_KB="$(du -sk --exclude="$STAGE_DIR/DEBIAN" "$STAGE_DIR" | awk '{print $1}')"
printf 'Installed-Size: %s\n' "$INSTALLED_KB" >> "$STAGE_DIR/DEBIAN/control"

# Generate DEBIAN/md5sums for integrity checks and lintian hygiene.
(
    cd "$STAGE_DIR"
    find usr -type f -print0 | LC_ALL=C sort -z | xargs -0 md5sum > DEBIAN/md5sums
)
chmod 0644 "$STAGE_DIR/DEBIAN/md5sums"

DEB_PATH="$ROOT_DIR/dist/${PKG_NAME}.deb"
dpkg-deb --build --root-owner-group "$STAGE_DIR" "$DEB_PATH"

(cd "$ROOT_DIR/dist" && sha256sum "${PKG_NAME}.deb" > SHA256SUMS.txt)
echo "[package] Built $DEB_PATH (app $APP_VERSION, deb $VERSION) and dist/SHA256SUMS.txt"
