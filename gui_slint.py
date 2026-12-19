#!/usr/bin/env python3
"""n2md Slint GUI — Nothing to Markdown (시제품)

변환 로직은 main.get_converter 를 그대로 쓴다.
UI 정의는 ui/main.slint, 이 파일은 콜백·스레드·파일 대화상자만 맡는다.
"""
import gc
import os
import platform
import shutil
import subprocess
import sys
import threading
from datetime import timedelta
from pathlib import Path
from urllib.parse import unquote, urlparse

import slint

APP_DIR = Path(getattr(sys, "_MEIPASS", Path(__file__).resolve().parent))
if str(APP_DIR) not in sys.path:
    sys.path.insert(0, str(APP_DIR))

from main import get_converter  # noqa: E402

VERSION = "0.1.0"
SUPPORTED_EXTENSIONS = {
    ".pdf", ".docx", ".hwp", ".hwpx", ".pptx", ".xlsx", ".xls", ".csv",
    ".epub", ".html", ".htm", ".odt", ".rtf", ".png", ".jpg", ".jpeg",
}
MUTED = slint.Color("#8888a0")
ACCENT_LIGHT = slint.Color("#818cf8")
SUCCESS = slint.Color("#22c55e")
WARNING = slint.Color("#f59e0b")
ERROR = slint.Color("#ef4444")


# ── 보조 함수 ──────────────────────────────────────────────

def ui_call(fn, *args):
    """백그라운드 스레드에서 Slint 이벤트 루프로 작업을 넘긴다."""
    slint.native.invoke_from_event_loop(lambda: fn(*args))


def debug(msg: str):
    if os.environ.get("N2MD_DEBUG"):
        print(f"[n2md] {msg}", file=sys.stderr, flush=True)


def get_unique_filename(filepath: Path) -> Path:
    if not filepath.exists():
        return filepath
    stem, suffix, parent = filepath.stem, filepath.suffix, filepath.parent
    n = 1
    while True:
        candidate = parent / f"{stem}_{n}{suffix}"
        if not candidate.exists():
            return candidate
        n += 1


def detect_dark_theme() -> bool:
    system = platform.system()
    try:
        if system == "Windows":
            import winreg
            key = winreg.OpenKey(
                winreg.HKEY_CURRENT_USER,
                r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            )
            value, _ = winreg.QueryValueEx(key, "AppsUseLightTheme")
            return value == 0
        if system == "Linux" and shutil.which("gsettings"):
            out = subprocess.run(
                ["gsettings", "get", "org.gnome.desktop.interface", "color-scheme"],
                capture_output=True, text=True, timeout=2,
            ).stdout
            if "dark" in out:
                return True
            out = subprocess.run(
                ["gsettings", "get", "org.gnome.desktop.interface", "gtk-theme"],
                capture_output=True, text=True, timeout=2,
            ).stdout
            return "dark" in out.lower()
        if system == "Darwin":
            out = subprocess.run(
                ["defaults", "read", "-g", "AppleInterfaceStyle"],
                capture_output=True, text=True, timeout=2,
            ).stdout
            return "Dark" in out
    except Exception:
        pass
    return True


def parse_dropped_text(text: str) -> list[str]:
    """드롭 데이터(text/uri-list 또는 경로 목록)를 로컬 경로 목록으로 바꾼다."""
    paths = []
    for line in text.replace("\r", "\n").split("\n"):
        line = line.strip().strip("\x00")
        if not line or line.startswith("#"):
            continue
        if line.startswith("file:"):
            p = unquote(urlparse(line).path)
            if platform.system() == "Windows" and len(p) > 2 and p[0] == "/" and p[2] == ":":
                p = p[1:]
            line = p
        paths.append(line)
    return paths


def _tk_dialog(kind: str, title: str) -> list[str]:
    import tkinter
    from tkinter import filedialog
    root = tkinter.Tk()
    root.withdraw()
    try:
        root.attributes("-topmost", True)
    except Exception:
        pass
    try:
        if kind == "files":
            types = [("지원 문서", " ".join(f"*{e}" for e in sorted(SUPPORTED_EXTENSIONS))),
                     ("모든 파일", "*.*")]
            return list(filedialog.askopenfilenames(parent=root, title=title, filetypes=types))
        result = filedialog.askdirectory(parent=root, title=title)
        return [result] if result else []
    finally:
        root.destroy()


def file_dialog(kind: str, title: str) -> list[str]:
    """파일/폴더 선택 대화상자. 리눅스는 zenity·kdialog 를 먼저 쓰고 없으면 tkinter."""
    if platform.system() == "Linux":
        if shutil.which("zenity"):
            cmd = ["zenity", "--file-selection", f"--title={title}"]
            if kind == "files":
                pattern = " ".join(f"*{e}" for e in sorted(SUPPORTED_EXTENSIONS))
                cmd += ["--multiple", "--separator=\n", f"--file-filter=지원 문서 | {pattern}",
                        "--file-filter=모든 파일 | *"]
            else:
                cmd.append("--directory")
            r = subprocess.run(cmd, capture_output=True, text=True)
            return [line for line in r.stdout.splitlines() if line]
        if shutil.which("kdialog"):
            if kind == "files":
                cmd = ["kdialog", "--title", title, "--multiple", "--separate-output",
                       "--getopenfilename", str(Path.home())]
            else:
                cmd = ["kdialog", "--title", title, "--getexistingdirectory", str(Path.home())]
            r = subprocess.run(cmd, capture_output=True, text=True)
            return [line for line in r.stdout.splitlines() if line]
    return _tk_dialog(kind, title)


# ── 앱 ──────────────────────────────────────────────────

class N2MDApp:
    def __init__(self):
        ui = slint.load_file(APP_DIR / "ui" / "main.slint")
        self.win = ui.MainWindow()
        self.files = slint.ListModel([])
        self.logs = slint.ListModel([])
        self.dialog_open = False

        w = self.win
        w.apply_theme(detect_dark_theme())
        w.version = VERSION
        w.files = self.files
        w.log_lines = self.logs

        w.add_files = self.on_add_files
        w.clear_files = self.on_clear_files
        w.remove_file = self.on_remove_file
        w.browse_output = self.on_browse_output
        w.start_convert = self.on_start_convert
        w.clear_log = self.on_clear_log
        w.toggle_theme = self.on_toggle_theme
        w.files_dropped = self.on_files_dropped
        w.drag_entered = lambda: debug("drag-entered")

    # 상태 갱신 (항상 이벤트 루프 스레드에서 호출)
    def log(self, msg: str):
        for line in msg.split("\n"):
            self.logs.append(line)
        slint.Timer.single_shot(timedelta(milliseconds=30), self._bump_log_tick)

    def _bump_log_tick(self):
        self.win.log_tick = self.win.log_tick + 1

    def set_status(self, text: str, color: slint.Color):
        self.win.status_text = text
        self.win.status_color = color

    def add_paths(self, paths):
        existing = {self.files[i]["path"] for i in range(len(self.files))}
        added = 0
        for p in paths:
            path = Path(p)
            if path.is_dir():
                self.log(f"[건너뜀] 폴더는 폴더 일괄 변환에서 다룬다: {path.name}")
                continue
            if path.suffix.lower() not in SUPPORTED_EXTENSIONS:
                self.log(f"[건너뜀] 지원하지 않는 형식: {path.name}")
                continue
            if str(path) in existing:
                continue
            self.files.append({"path": str(path), "name": path.name, "status": "대기", "detail": ""})
            existing.add(str(path))
            added += 1
        if added:
            self.log(f"파일 {added}개 추가")
            self.set_status(f"파일 {len(self.files)}개 대기", ACCENT_LIGHT)
        return added

    # 파일 대화상자는 별도 스레드에서 띄워 UI 이벤트 루프를 막지 않는다.
    def _run_dialog(self, kind, title, on_result):
        if self.dialog_open:
            return
        self.dialog_open = True

        def worker():
            try:
                result = file_dialog(kind, title)
            except Exception as e:
                result = []
                ui_call(self.log, f"[오류] 대화상자: {e}")
            ui_call(self._dialog_done, on_result, result)

        threading.Thread(target=worker, daemon=True).start()

    def _dialog_done(self, on_result, result):
        self.dialog_open = False
        if result:
            on_result(result)

    def on_add_files(self):
        self._run_dialog("files", "변환할 파일 선택", self.add_paths)

    def on_browse_output(self):
        def set_dir(result):
            self.win.output_dir = result[0]
        self._run_dialog("dir", "저장 폴더 선택", set_dir)

    def on_clear_files(self):
        self.files = slint.ListModel([])
        self.win.files = self.files
        self.win.progress = 0
        self.set_status("준비", MUTED)

    def on_remove_file(self, index: int):
        if 0 <= index < len(self.files):
            del self.files[index]

    def on_clear_log(self):
        self.logs = slint.ListModel([])
        self.win.log_lines = self.logs

    def on_toggle_theme(self):
        self.win.apply_theme(not self.win.Theme.dark)

    def on_files_dropped(self, event):
        data = event["data"]
        text = data.plain_text if data is not None else None
        debug(f"dropped: plain_text={text!r} has_image={getattr(data, 'has_image', None)}")
        if not text:
            self.log("[드롭] 텍스트 데이터가 없는 드롭 (파일 목록을 받지 못함)")
            return
        paths = parse_dropped_text(text)
        self.log(f"[드롭] {len(paths)}개 항목 수신")
        self.add_paths(paths)

    def on_start_convert(self):
        if self.win.converting:
            return
        jobs = [(i, self.files[i]["path"]) for i in range(len(self.files))
                if self.files[i]["status"] != "완료"]
        if not jobs:
            self.set_status("변환할 파일이 없다 (모두 완료)", WARNING)
            return
        out_dir_str = self.win.output_dir.strip()
        self.win.converting = True
        self.win.progress = 0
        self.set_status("변환 중...", ACCENT_LIGHT)
        self.log("─" * 40)
        self.log(f"파일 변환 시작 (총 {len(jobs)}개)")
        # Slint 객체(PyStruct 등)는 만든 스레드에서만 해제돼야 한다. 순환 GC 가
        # 워커 스레드에서 돌면 그 규칙이 깨져 패닉하므로, 변환 중에는 자동 GC 를
        # 멈추고 끝난 뒤 이벤트 루프 스레드에서 수거한다.
        gc.disable()
        threading.Thread(target=self._convert_worker, args=(jobs, out_dir_str), daemon=True).start()

    def _set_item(self, index: int, path: str, status: str, detail: str):
        # 변환 중 목록이 바뀌었을 수 있으므로 경로로 다시 찾는다.
        if not (0 <= index < len(self.files) and self.files[index]["path"] == path):
            index = next((i for i in range(len(self.files)) if self.files[i]["path"] == path), -1)
            if index < 0:
                return
        item = dict(self.files[index])
        item["status"], item["detail"] = status, detail
        self.files[index] = item

    def _convert_worker(self, jobs, out_dir_str):
        ok_count = 0
        for n, (index, p) in enumerate(jobs, 1):
            src = Path(p)
            ui_call(self.log, f"  변환 중: {src.name}")
            try:
                if not src.exists():
                    raise FileNotFoundError("파일 없음")
                converter = get_converter(src.suffix)
                if not converter:
                    raise ValueError(f"지원하지 않는 확장자: {src.suffix}")
                markdown = converter.convert(src)
                out_dir = Path(out_dir_str) if out_dir_str else src.parent
                out_dir.mkdir(parents=True, exist_ok=True)
                target = get_unique_filename(out_dir / f"{src.stem}.md")
                target.write_text(markdown, encoding="utf-8")
                ok_count += 1
                ui_call(self._set_item, index, p, "완료", target.name)
                ui_call(self.log, f"  [완료] {target}")
            except Exception as e:
                msg = str(e) or type(e).__name__
                ui_call(self._set_item, index, p, "실패", msg[:80])
                ui_call(self.log, f"  [실패] {src.name}: {msg}")
            ui_call(setattr, self.win, "progress", n / len(jobs))
        ui_call(self._convert_done, ok_count, len(jobs))

    def _convert_done(self, ok_count: int, total: int):
        self.win.converting = False
        gc.enable()
        gc.collect()
        self.log(f"변환 끝: 성공 {ok_count} / {total}")
        color = SUCCESS if ok_count == total else (WARNING if ok_count else ERROR)
        self.set_status(f"완료 — 성공 {ok_count} / {total}", color)

    def run(self, initial_paths=None):
        self.log(f"n2md v{VERSION} (Slint {self._slint_version()})")
        if initial_paths:
            self.add_paths(initial_paths)
        if os.environ.get("N2MD_AUTOCONVERT"):
            slint.Timer.single_shot(timedelta(milliseconds=300), self.on_start_convert)
        if os.environ.get("N2MD_SNAPSHOT"):
            slint.Timer.single_shot(timedelta(seconds=float(os.environ.get("N2MD_SNAPSHOT_DELAY", "8"))),
                                    self._snapshot_and_quit)
        self.win.run()

    def _snapshot_and_quit(self):
        """검증용: 창 내용을 PNG 로 저장하고 종료한다 (N2MD_SNAPSHOT=경로)."""
        img = self.win.window.take_snapshot()
        import numpy as np
        import pymupdf
        arr = np.ascontiguousarray(np.asarray(img), dtype=np.uint8)
        h, w = arr.shape[:2]
        pix = pymupdf.Pixmap(pymupdf.csRGB, w, h, arr[:, :, :4].tobytes(), True)
        pix.save(os.environ["N2MD_SNAPSHOT"])
        slint.quit_event_loop()

    @staticmethod
    def _slint_version() -> str:
        try:
            from importlib.metadata import version
            return version("slint")
        except Exception:
            return "?"


def main():
    if platform.system() == "Linux":
        slint.set_xdg_app_id("io.github.from104.n2md")
    N2MDApp().run([a for a in sys.argv[1:] if not a.startswith("-")])


if __name__ == "__main__":
    main()
