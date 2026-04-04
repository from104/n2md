#!/bin/bash
# n2md AppImage 빌드 스크립트
# 사전 요구: Python 3.10+, pip, appimagetool
set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
BUILD_DIR="$PROJECT_DIR/build/appimage"
APP_DIR="$BUILD_DIR/n2md.AppDir"

echo "═══════════════════════════════════════════════"
echo "  n2md AppImage 빌드"
echo "═══════════════════════════════════════════════"

# 1. Clean
rm -rf "$BUILD_DIR"
mkdir -p "$APP_DIR/usr/bin" "$APP_DIR/usr/share/applications" "$APP_DIR/usr/share/icons/hicolor/256x256/apps" "$APP_DIR/usr/share/metainfo"

# 2. Install Python + deps into AppDir using Nuitka or PyInstaller
echo "[1/4] Python 환경 구성 중..."
python3 -m venv "$BUILD_DIR/venv"
source "$BUILD_DIR/venv/bin/activate"
pip install -q -r "$PROJECT_DIR/requirements.txt"
pip install -q nuitka ordered-set

# 3. Build with Nuitka (single binary)
echo "[2/4] Nuitka로 바이너리 빌드 중... (시간이 걸립니다)"
cd "$PROJECT_DIR"
python3 -m nuitka \
    --standalone \
    --onefile \
    --output-dir="$BUILD_DIR/nuitka_out" \
    --output-filename=n2md \
    --enable-plugin=pyside6 \
    --include-package=converters \
    --include-module=main \
    --nofollow-import-to=tkinter \
    --nofollow-import-to=customtkinter \
    --nofollow-import-to=tkinterdnd2 \
    gui_qt.py

cp "$BUILD_DIR/nuitka_out/n2md" "$APP_DIR/usr/bin/n2md"

# 4. Desktop & metadata
echo "[3/4] 메타데이터 복사 중..."
cp "$SCRIPT_DIR/n2md.desktop" "$APP_DIR/usr/share/applications/"
cp "$SCRIPT_DIR/n2md.desktop" "$APP_DIR/"
cp "$SCRIPT_DIR/io.github.from104.n2md.metainfo.xml" "$APP_DIR/usr/share/metainfo/"

# Icon (generate simple SVG if not exists)
if [ -f "$PROJECT_DIR/packaging/n2md.png" ]; then
    cp "$PROJECT_DIR/packaging/n2md.png" "$APP_DIR/usr/share/icons/hicolor/256x256/apps/n2md.png"
    cp "$PROJECT_DIR/packaging/n2md.png" "$APP_DIR/n2md.png"
else
    echo "  [주의] 아이콘 파일 없음 — packaging/n2md.png를 추가하세요"
    # 임시 1x1 png
    python3 -c "
from PIL import Image
img = Image.new('RGBA', (256, 256), (99, 102, 241, 255))
img.save('$APP_DIR/n2md.png')
img.save('$APP_DIR/usr/share/icons/hicolor/256x256/apps/n2md.png')
" 2>/dev/null || echo "  Pillow 없어 아이콘 생성 건너뜀"
fi

# AppRun
cat > "$APP_DIR/AppRun" << 'APPRUN'
#!/bin/bash
SELF="$(readlink -f "$0")"
HERE="${SELF%/*}"
exec "${HERE}/usr/bin/n2md" "$@"
APPRUN
chmod +x "$APP_DIR/AppRun"

# 5. Package
echo "[4/4] AppImage 패키징 중..."
if command -v appimagetool &>/dev/null; then
    ARCH=$(uname -m) appimagetool "$APP_DIR" "$PROJECT_DIR/dist/n2md-$(uname -m).AppImage"
    echo ""
    echo "═══════════════════════════════════════════════"
    echo "  빌드 완료: dist/n2md-$(uname -m).AppImage"
    echo "═══════════════════════════════════════════════"
else
    echo ""
    echo "[오류] appimagetool이 설치되지 않았습니다."
    echo "  다운로드: https://github.com/AppImage/appimagetool/releases"
    echo "  AppDir은 $APP_DIR 에 준비되어 있습니다."
    exit 1
fi
