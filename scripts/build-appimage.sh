#!/usr/bin/env bash
# Build a one-click Linux AppImage for BCF.
#
#   ./scripts/build-appimage.sh            # builds release binary + AppImage
#   SKIP_BUILD=1 ./scripts/build-appimage.sh
#
# Output: dist/BCF-<version>-x86_64.AppImage  (chmod +x and double-click)
#
# Tools (linuxdeploy, appimagetool) are downloaded once into
# build/appimage-tools/ - no system packages beyond the usual Rust build
# dependencies are required. Works headless (no FUSE needed).
set -euo pipefail

cd "$(dirname "$0")/.."
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
OUT_NAME="BCF-${VERSION}-x86_64.AppImage"
APPDIR="build/appimage/AppDir"
TOOLS="build/appimage-tools"
mkdir -p "$TOOLS" dist

if [ "${SKIP_BUILD:-0}" != "1" ]; then
	echo "==> cargo build --release"
	cargo build --release
fi
test -x target/release/bcf || {
	echo "target/release/bcf missing (build first)"
	exit 1
}

echo "==> staging AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
	"$APPDIR/usr/share/applications" \
	"$APPDIR/usr/share/icons/hicolor/256x256/apps"
cp target/release/bcf "$APPDIR/usr/bin/bcf"
cp packaging/linux/bcf.desktop "$APPDIR/usr/share/applications/bcf.desktop"
cp packaging/linux/bcf.desktop "$APPDIR/bcf.desktop"
cp assets/bcf-256.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/bcf.png"
cp assets/bcf-256.png "$APPDIR/bcf.png"
ln -sf bcf.png "$APPDIR/.DirIcon"

get_tool() { # name url
	if [ ! -x "$TOOLS/$1" ]; then
		echo "==> downloading $1"
		wget -q -O "$TOOLS/$1.tmp" "$2"
		mv "$TOOLS/$1.tmp" "$TOOLS/$1"
		chmod +x "$TOOLS/$1"
	fi
}
get_tool linuxdeploy-x86_64.AppImage \
	"https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage"
get_tool appimagetool-x86_64.AppImage \
	"https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"

export APPIMAGE_EXTRACT_AND_RUN=1
export ARCH=x86_64
export VERSION

echo "==> linuxdeploy: bundling shared libraries"
# winit/glutin dlopen the X11/Wayland stack at runtime, so plain ldd-based
# bundling finds almost nothing. Name those libraries explicitly so the
# AppImage works on minimal installs too. Host GL/EGL is deliberately NOT
# bundled (it must match the user's GPU driver); the X11/Wayland/xkbcommon
# client libraries are.
LIB_ARGS=()
for lib in libxcb.so.1 libxcb-render.so.0 libxcb-shape.so.0 libxcb-xfixes.so.0 \
	libxcb-randr.so.0 libX11.so.6 libX11-xcb.so.1 libXcursor.so.1 \
	libXi.so.6 libxkbcommon.so.0 libxkbcommon-x11.so.0 \
	libwayland-client.so.0 libwayland-cursor.so.0 libwayland-egl.so.1; do
	p="$(ldconfig -p 2>/dev/null | grep -m1 -- "$lib" | awk '{print $NF}')" || true
	if [ -n "$p" ] && [ -e "$p" ]; then
		LIB_ARGS+=(--library "$p")
	else
		echo "    (host library not found, skipping: $lib)"
	fi
done

"$TOOLS/linuxdeploy-x86_64.AppImage" \
	--appdir "$APPDIR" \
	--executable "$APPDIR/usr/bin/bcf" \
	--desktop-file "$APPDIR/usr/share/applications/bcf.desktop" \
	--icon-file "$APPDIR/usr/share/icons/hicolor/256x256/apps/bcf.png" \
	"${LIB_ARGS[@]:+${LIB_ARGS[@]}}" \
	--exclude-library 'libGL.so*' \
	--exclude-library 'libEGL.so*' \
	--exclude-library 'libOpenGL.so*' \
	--exclude-library 'libGLX.so*' \
	--exclude-library 'libGLdispatch.so*' \
	--exclude-library 'libdrm.so*'

echo "==> appimagetool: packing $OUT_NAME"
"$TOOLS/appimagetool-x86_64.AppImage" "$APPDIR" "dist/$OUT_NAME"
chmod +x "dist/$OUT_NAME"
echo "DONE: dist/$OUT_NAME ($(du -h "dist/$OUT_NAME" | cut -f1))"
