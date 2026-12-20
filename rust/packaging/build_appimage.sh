#!/bin/bash
# n2md (Rust 판) AppImage 빌드
#
# 필요: cargo, mksquashfs (squashfs-tools), AppImage type2 런타임 파일
#   런타임: https://github.com/AppImage/type2-runtime/releases 의 runtime-x86_64
#   지정: APPIMAGE_RUNTIME=/경로/runtime-x86_64 (없으면 appimagetool 이 있으면 그것을 쓴다)
# 결과: rust/dist/n2md-<버전>-x86_64.AppImage
#   ./n2md-*.AppImage              GUI
#   ./n2md-*.AppImage convert 파일  CLI
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
RUST_DIR="$(dirname "$HERE")"
TARGET_DIR="${CARGO_TARGET_DIR:-$RUST_DIR/target}"
PROFILE="${PROFILE:-dist}"
ARCH="$(uname -m)"
VERSION="$(grep -m1 '^version' "$RUST_DIR/Cargo.toml" | cut -d'"' -f2)"
BUILD="$RUST_DIR/build/appimage"
APPDIR="$BUILD/n2md.AppDir"
OUT="$RUST_DIR/dist/n2md-$VERSION-$ARCH.AppImage"
ID=io.github.from104.n2md

echo "[1/4] cargo build --profile $PROFILE"
if [ "${SKIP_BUILD:-0}" != 1 ]; then
    (cd "$RUST_DIR" && cargo build --profile "$PROFILE" -p n2md-gui -p n2md-cli)
fi
BIN="$TARGET_DIR/$PROFILE"

echo "[2/4] AppDir 구성"
rm -rf "$BUILD"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/metainfo" \
    "$APPDIR/usr/share/icons/hicolor/256x256/apps" "$APPDIR/usr/share/doc/n2md"
install -m755 "$BIN/n2md-gui" "$BIN/n2md" "$APPDIR/usr/bin/"
install -m644 "$HERE/$ID.desktop" "$APPDIR/usr/share/applications/"
install -m644 "$HERE/$ID.metainfo.xml" "$APPDIR/usr/share/metainfo/"
install -m644 "$HERE/n2md.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/$ID.png"
cp "$HERE/$ID.desktop" "$APPDIR/"
cp "$HERE/n2md.png" "$APPDIR/$ID.png"
ln -sf "$ID.png" "$APPDIR/.DirIcon"
for f in "$RUST_DIR/THIRD_PARTY_LICENSES.html" "$HERE/LICENSE-Slint-Royalty-free-2.0.md" "$RUST_DIR/../LICENSE"; do
    [ -f "$f" ] && install -m644 "$f" "$APPDIR/usr/share/doc/n2md/"
done

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
# 첫 인자가 convert 또는 --help/--version 이면 CLI, 아니면 GUI
HERE="$(dirname "$(readlink -f "$0")")"
case "${1:-}" in
    convert|--help|-h|--version|-V) exec "$HERE/usr/bin/n2md" "$@" ;;
    *) exec "$HERE/usr/bin/n2md-gui" "$@" ;;
esac
APPRUN
chmod 755 "$APPDIR/AppRun"

echo "[3/4] squashfs"
mkdir -p "$(dirname "$OUT")"
if [ -n "${APPIMAGE_RUNTIME:-}" ]; then
    mksquashfs "$APPDIR" "$BUILD/app.squashfs" -root-owned -noappend -comp zstd -quiet
    echo "[4/4] 런타임 + squashfs → $OUT"
    cat "$APPIMAGE_RUNTIME" "$BUILD/app.squashfs" > "$OUT"
    chmod 755 "$OUT"
elif command -v appimagetool >/dev/null; then
    echo "[4/4] appimagetool"
    ARCH="$ARCH" appimagetool --comp zstd "$APPDIR" "$OUT"
else
    echo "APPIMAGE_RUNTIME 도 appimagetool 도 없음. AppDir: $APPDIR" >&2
    exit 1
fi
echo "완료: $OUT ($(stat -c%s "$OUT") 바이트)"
