#!/bin/sh
# n2md AppImage 를 사용자 계정에 설치한다(관리자 권한 불필요).
#
#   sh install-appimage.sh [n2md-<버전>-x86_64.AppImage]   설치 또는 갱신
#   sh install-appimage.sh --uninstall                     제거
#
# 경로를 주지 않으면 이 스크립트 옆, 그다음 현재 폴더에서 가장 새 n2md-*-x86_64.AppImage 를 쓴다.
# 하는 일:
#   ~/.local/opt/n2md/n2md-x86_64.AppImage                 AppImage 사본
#   ~/.local/bin/n2md                                     CLI 실행 스크립트 (n2md convert ...)
#   ~/.local/share/applications/io.github.from104.n2md.desktop   앱 메뉴 항목
#   ~/.local/share/icons/hicolor/{256x256,scalable}/apps/        아이콘
set -eu

ID=io.github.from104.n2md
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
OPT="$HOME/.local/opt/n2md"
APP="$OPT/n2md-x86_64.AppImage"
BIN="$HOME/.local/bin/n2md"
DESKTOP="$DATA/applications/$ID.desktop"
ICON_PNG="$DATA/icons/hicolor/256x256/apps/$ID.png"
ICON_SVG="$DATA/icons/hicolor/scalable/apps/$ID.svg"

refresh() {
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$DATA/applications" 2>/dev/null || true
    command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t "$DATA/icons/hicolor" 2>/dev/null || true
}

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$DESKTOP" "$ICON_PNG" "$ICON_SVG" "$APP"
    # 이 스크립트가 만든 실행 스크립트일 때만 지운다
    if [ -f "$BIN" ] && grep -q "^# n2md-install-appimage" "$BIN" 2>/dev/null; then rm -f "$BIN"; fi
    rmdir "$OPT" 2>/dev/null || true
    refresh
    echo "n2md 를 제거했다. 받은 다듬기 모델(~/.local/share/n2md/models)은 남겨 두었다."
    exit 0
fi

SRC="${1:-}"
if [ -z "$SRC" ]; then
    HERE="$(cd "$(dirname "$0")" && pwd)"
    SRC="$(ls -1 "$HERE"/n2md-*-x86_64.AppImage ./n2md-*-x86_64.AppImage 2>/dev/null | sort -V | tail -n 1 || true)"
fi
if [ -z "$SRC" ] || [ ! -f "$SRC" ]; then
    echo "n2md AppImage 를 찾지 못했다. 경로를 인자로 준다: sh $0 <n2md-…-x86_64.AppImage>" >&2
    exit 1
fi
SRC="$(cd "$(dirname "$SRC")" && pwd)/$(basename "$SRC")"

mkdir -p "$OPT" "$(dirname "$BIN")" "$DATA/applications" "$(dirname "$ICON_PNG")" "$(dirname "$ICON_SVG")"
# 실행 중인 판을 덮어쓰지 않도록 새 파일로 복사한 뒤 바꿔 넣는다
cp "$SRC" "$APP.new"
chmod 755 "$APP.new"
mv -f "$APP.new" "$APP"

# 아이콘·데스크톱 항목은 AppImage 안에서 꺼낸다(FUSE 없이 동작)
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
(cd "$TMP" && "$APP" --appimage-extract "usr/share/icons/*" >/dev/null 2>&1 && "$APP" --appimage-extract "$ID.desktop" >/dev/null 2>&1) || {
    echo "AppImage 를 풀지 못했다: $SRC" >&2
    exit 1
}
R="$TMP/squashfs-root"
[ -f "$R/usr/share/icons/hicolor/256x256/apps/$ID.png" ] && cp "$R/usr/share/icons/hicolor/256x256/apps/$ID.png" "$ICON_PNG"
[ -f "$R/usr/share/icons/hicolor/scalable/apps/$ID.svg" ] && cp "$R/usr/share/icons/hicolor/scalable/apps/$ID.svg" "$ICON_SVG"

# FUSE 가 없으면 AppImage 가 바로 실행되지 않는다. 그때는 풀어서 실행하는 방식으로 잇는다
RUN="\"$APP\""
if VER="$("$APP" --version 2>/dev/null)"; then
    :
else
    if VER="$(APPIMAGE_EXTRACT_AND_RUN=1 "$APP" --version 2>/dev/null)"; then
        RUN="env APPIMAGE_EXTRACT_AND_RUN=1 \"$APP\""
        echo "FUSE 를 쓸 수 없어 실행할 때마다 풀어서 실행한다(조금 느리다). libfuse2 또는 fuse3 를 설치하면 빨라진다."
    else
        echo "AppImage 가 실행되지 않는다: $APP" >&2
        exit 1
    fi
fi

sed -e "s|^Exec=.*|Exec=$RUN %F|" -e "/^TryExec=/d" "$R/$ID.desktop" > "$DESKTOP"
printf 'TryExec=%s\n' "$APP" >> "$DESKTOP"
chmod 644 "$DESKTOP"

if [ -e "$BIN" ] && ! grep -q "^# n2md-install-appimage" "$BIN" 2>/dev/null; then
    echo "$BIN 이 이미 있어 CLI 실행 스크립트는 만들지 않았다. CLI 는 \"$APP\" convert … 로 쓴다."
else
    printf '#!/bin/sh\n# n2md-install-appimage\nexec %s "$@"\n' "$RUN" > "$BIN"
    chmod 755 "$BIN"
fi
refresh

echo "설치했다: $VER"
echo "  앱 메뉴: n2md"
echo "  CLI: n2md convert <파일>  ($HOME/.local/bin 이 PATH 에 있어야 한다)"
echo "  제거: sh $0 --uninstall"
