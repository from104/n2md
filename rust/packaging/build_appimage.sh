#!/bin/bash
# n2md (Rust 판) AppImage 빌드
#
# 배포판은 GPU(Vulkan) 내장 엔진판 하나다. GPU 가 없거나 Vulkan 초기화가 안 되면 CPU 로 돈다.
# 필요: cargo, mksquashfs (squashfs-tools), AppImage type2 런타임 파일
#   Vulkan 빌드: libvulkan-dev, glslc, SPIRV-Headers (README "GPU 가속" 참고)
#   FEATURES 로 기능을 바꿀 수 있다. FEATURES= (빈 값)이면 내장 엔진 없는 판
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
FEATURES="${FEATURES-n2md-gui/embedded-llm-vulkan,n2md-cli/embedded-llm-vulkan}"
ARCH="$(uname -m)"
VERSION="$(grep -m1 '^version' "$RUST_DIR/Cargo.toml" | cut -d'"' -f2)"
BUILD="$RUST_DIR/build/appimage"
APPDIR="$BUILD/n2md.AppDir"
OUT="$RUST_DIR/dist/n2md-$VERSION-$ARCH.AppImage"
ID=io.github.from104.n2md

echo "[1/4] cargo build --profile $PROFILE --features '$FEATURES'"
if [ "${SKIP_BUILD:-0}" != 1 ]; then
    (cd "$RUST_DIR" && cargo build --profile "$PROFILE" -p n2md-gui -p n2md-cli ${FEATURES:+--features "$FEATURES"})
fi
BIN="$TARGET_DIR/$PROFILE"

echo "[2/4] AppDir 구성"
rm -rf "$BUILD"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/metainfo" \
    "$APPDIR/usr/share/icons/hicolor/256x256/apps" "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
    "$APPDIR/usr/share/doc/n2md"
install -m755 "$BIN/n2md-gui" "$BIN/n2md" "$APPDIR/usr/bin/"
install -m644 "$HERE/$ID.desktop" "$APPDIR/usr/share/applications/"
install -m644 "$HERE/$ID.metainfo.xml" "$APPDIR/usr/share/metainfo/"
install -m644 "$HERE/n2md.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/$ID.png"
install -m644 "$HERE/n2md.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/$ID.svg"
cp "$HERE/$ID.desktop" "$APPDIR/"
cp "$HERE/n2md.png" "$APPDIR/$ID.png"
ln -sf "$ID.png" "$APPDIR/.DirIcon"
# Vulkan 로더: 시스템 libvulkan.so.1 을 쓰는 것이 원칙이다(드라이버와 짝이 맞는 판).
# 로더가 아예 없는 시스템에서도 실행되도록 예비본을 넣고, AppRun 이 시스템에 없을 때만 쓴다.
if ldd "$BIN/n2md" | grep -q 'libvulkan.so.1'; then
    VK="$(ldd "$BIN/n2md" | awk '/libvulkan.so.1/{print $3}')"
    install -Dm644 "$(readlink -f "$VK")" "$APPDIR/usr/lib/vulkan-fallback/libvulkan.so.1"
fi
# X11 보조 라이브러리 예비본: winit 이 dlopen 하는 것 중 최소 설치(창 관리자만 깐 시스템, 컨테이너)에
# 빠지기 쉬운 것들이다. 없으면 GUI 가 시작하지 못한다. AppRun 이 시스템에 없는 것만 잇는다. 모두 MIT/X11 라이선스.
X11_FALLBACK="libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1 libXcursor.so.1 libXfixes.so.3"
for n in $X11_FALLBACK; do
    p="$(/sbin/ldconfig -p | awk -v n="$n" '$1 == n && /x86-64/ { print $NF; exit }')"
    if [ -z "$p" ]; then
        echo "빌드 기계에 $n 이 없다 (Debian·Ubuntu: libxkbcommon-x11-0 libxcursor1)" >&2
        exit 1
    fi
    # 라이브러리마다 폴더를 따로 둔다. AppRun 이 빠진 것의 폴더만 LD_LIBRARY_PATH 에 더한다
    install -Dm644 "$(readlink -f "$p")" "$APPDIR/usr/lib/x11-fallback/$n/$n"
    if command -v dpkg >/dev/null && pkg="$(dpkg -S "$(readlink -f "$p")" 2>/dev/null | cut -d: -f1 | head -1)" && [ -f "/usr/share/doc/$pkg/copyright" ]; then
        install -Dm644 "/usr/share/doc/$pkg/copyright" "$APPDIR/usr/share/doc/n2md/x11-fallback/$pkg.copyright"
    fi
done
for f in "$RUST_DIR/THIRD_PARTY_LICENSES.html" "$HERE/LICENSE-Slint-Royalty-free-2.0.md" "$RUST_DIR/../LICENSE"; do
    [ -f "$f" ] && install -m644 "$f" "$APPDIR/usr/share/doc/n2md/"
done

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
# 첫 인자가 convert 또는 --help/--version 이면 CLI, 아니면 GUI
HERE="$(dirname "$(readlink -f "$0")")"
# 시스템에 Vulkan 로더가 없을 때만 예비본을 쓴다 (없어도 CPU 로 돈다)
VK_SYS="$(/sbin/ldconfig -p 2>/dev/null | awk '/libvulkan\.so\.1 \(libc6,x86-64\)/{print $NF; exit}')"
if [ -d "$HERE/usr/lib/vulkan-fallback" ] && { [ -z "$VK_SYS" ] || [ ! -s "$VK_SYS" ]; }; then
    export LD_LIBRARY_PATH="$HERE/usr/lib/vulkan-fallback${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
# GUI 가 dlopen 하는 X11 보조 라이브러리 중 시스템에 없는 것만 예비본으로 잇는다.
# LD_LIBRARY_PATH 는 시스템 경로보다 먼저 찾으므로 라이브러리마다 따로 둔 폴더 중 빠진 것만 더한다.
# 쓰기 가능한 임시 폴더를 쓰지 않는다(다른 사용자가 미리 만들어 라이브러리를 심을 수 있다).
FB="$HERE/usr/lib/x11-fallback"
if [ -d "$FB" ]; then
    LIBS="$(/sbin/ldconfig -p 2>/dev/null)"
    missing() {
        ! printf '%s\n' "$LIBS" | awk -v n="$1" '$1 == n && /x86-64/ { found = 1 } END { exit !found }'
    }
    # libxkbcommon-x11 은 libxkbcommon 의 내부 구조체를 그대로 쓴다. 한쪽만 예비본이면 판이 어긋나 죽으므로 둘을 함께 바꾼다
    XKB=""
    if missing libxkbcommon.so.0 || missing libxkbcommon-x11.so.0; then XKB=1; fi
    ADD=""
    for d in "$FB"/lib*; do
        n="${d##*/}"
        case "$n" in
            libxkbcommon*) [ -n "$XKB" ] || continue ;;
            *) missing "$n" || continue ;;
        esac
        ADD="${ADD:+$ADD:}$d"
    done
    [ -n "$ADD" ] && export LD_LIBRARY_PATH="$ADD${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
case "${1:-}" in
    convert|model-download|help|--help|-h|--version|-V) exec "$HERE/usr/bin/n2md" "$@" ;;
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
