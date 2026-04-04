#!/usr/bin/env python3
"""n2md PyInstaller 빌드 스크립트 - Windows 단일 exe 생성"""

import subprocess
import sys
import shutil
from pathlib import Path

PROJECT_DIR = Path(__file__).parent.resolve()
BUILD_VENV = PROJECT_DIR / ".build_venv"


def get_venv_python():
    """Find python in build venv (absolute path)."""
    for subdir in ("Scripts", "bin"):
        for name in ("python.exe", "python"):
            p = BUILD_VENV / subdir / name
            if p.exists():
                return str(p.resolve())
    raise FileNotFoundError(".build_venv 안에서 python을 찾을 수 없습니다.")


def ensure_venv():
    if BUILD_VENV.exists():
        print("[1/4] 빌드용 가상환경 확인 완료")
    else:
        print("[1/4] 빌드용 가상환경 생성 중...")
        subprocess.check_call([sys.executable, "-m", "venv", str(BUILD_VENV)])


def install_deps():
    py = get_venv_python()
    print("[2/4] 의존성 설치 중...")
    subprocess.check_call([py, "-m", "pip", "install", "-q", "--upgrade", "pip"])
    subprocess.check_call([py, "-m", "pip", "install", "-q", "-r", str(PROJECT_DIR / "requirements.txt")])
    subprocess.check_call([py, "-m", "pip", "install", "-q", "pyinstaller"])


def clean_previous():
    print("[3/4] 이전 빌드 정리 중...")
    for d in ["dist", "build"]:
        p = PROJECT_DIR / d
        if p.exists():
            try:
                shutil.rmtree(p)
            except OSError:
                # WebDAV/네트워크 드라이브에서 지연될 수 있음
                import time
                time.sleep(1)
                try:
                    shutil.rmtree(p)
                except OSError as e:
                    print(f"  [경고] {d}/ 폴더 삭제 실패 (무시): {e}")
    spec = PROJECT_DIR / "n2md.spec"
    if spec.exists():
        spec.unlink(missing_ok=True)


def build():
    print("[4/4] PyInstaller 빌드 중... (시간이 걸릴 수 있습니다)")
    print()

    py = get_venv_python()

    cmd = [
        py, "-m", "PyInstaller",
        "--noconfirm",
        "--onefile",
        "--windowed",
        "--name", "n2md",
        "--add-data", "converters;converters",
        "--add-data", "main.py;.",
        "--hidden-import", "customtkinter",
        "--hidden-import", "tkinterdnd2",
        "--hidden-import", "mammoth",
        "--hidden-import", "markdownify",
        "--hidden-import", "pptx",
        "--hidden-import", "pandas",
        "--hidden-import", "openpyxl",
        "--hidden-import", "tabulate",
        "--hidden-import", "docx",
        "--hidden-import", "lxml",
        "--hidden-import", "lxml.etree",
        "--hidden-import", "ebooklib",
        "--hidden-import", "ebooklib.epub",
        "--hidden-import", "requests",
        "--hidden-import", "odf",
        "--hidden-import", "striprtf",
        "--hidden-import", "pytesseract",
        "--hidden-import", "chardet",
        "--hidden-import", "bs4",
        "--hidden-import", "olefile",
        "--hidden-import", "pymupdf",
        "--hidden-import", "fitz",
        "--hidden-import", "pymupdf4llm",
        "--hidden-import", "reportlab",
        "--hidden-import", "google.genai",
        "--hidden-import", "typer",
        "--hidden-import", "rich",
        "--hidden-import", "PIL",
        "--collect-all", "customtkinter",
        "--collect-all", "tkinterdnd2",
        "gui.py",
    ]

    result = subprocess.run(cmd, cwd=str(PROJECT_DIR))
    return result.returncode == 0


def main():
    print("=" * 48)
    print("  n2md - Windows 단일 파일 빌드 (PyInstaller)")
    print("=" * 48)
    print()

    try:
        ensure_venv()
        install_deps()
        clean_previous()
        ok = build()
    except subprocess.CalledProcessError as e:
        print(f"\n[오류] 명령 실행 실패: {e}")
        ok = False
    except Exception as e:
        print(f"\n[오류] {e}")
        ok = False

    print()
    if ok:
        exe_path = PROJECT_DIR / "dist" / "n2md.exe"
        print("=" * 48)
        print(f"  빌드 완료!")
        print(f"  실행 파일: {exe_path}")
        print("=" * 48)
    else:
        print("[오류] 빌드에 실패했습니다.")

    print()
    try:
        input("아무 키나 누르면 종료합니다...")
    except EOFError:
        pass
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
