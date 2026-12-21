# -*- mode: python ; coding: utf-8 -*-
# n2md Slint GUI 단일 실행 파일 빌드
#   pyinstaller --noconfirm n2md-slint.spec
from PyInstaller.utils.hooks import collect_all, collect_submodules

datas = [('ui/main.slint', 'ui')]
binaries = []
hiddenimports = collect_submodules('converters') + [
    'mammoth', 'markdownify', 'pptx', 'pandas', 'openpyxl', 'tabulate', 'docx',
    'lxml', 'lxml.etree', 'ebooklib', 'ebooklib.epub', 'requests', 'odf', 'striprtf',
    'pytesseract', 'chardet', 'bs4', 'olefile', 'pymupdf', 'fitz', 'pymupdf4llm',
    'reportlab', 'google.genai', 'typer', 'rich', 'PIL', 'hwp5', 'hwp5.hwp5html',
    'hwp5.xmlmodel',
]
# slint: 네이티브 모듈(slint.abi3.so / .pyd)과 .pyi 등 패키지 파일 전부
for pkg in ('slint', 'pymupdf4llm'):
    d, b, h = collect_all(pkg)
    datas += d
    binaries += b
    hiddenimports += h

a = Analysis(
    ['gui_slint.py'],
    pathex=['.'],
    binaries=binaries,
    datas=datas,
    hiddenimports=hiddenimports,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=['PySide6', 'customtkinter', 'tkinterdnd2', 'pytest'],
    noarchive=False,
    optimize=0,
)
pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    a.binaries,
    a.datas,
    [],
    name='n2md-slint',
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    runtime_tmpdir=None,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)
