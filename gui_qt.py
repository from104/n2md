#!/usr/bin/env python3
"""n2md PySide6 GUI — Nothing to Markdown"""

import sys
import os
import platform
import threading
from pathlib import Path
from typing import Optional

from PySide6.QtWidgets import (
    QApplication, QMainWindow, QWidget, QVBoxLayout, QHBoxLayout,
    QGridLayout, QLabel, QPushButton, QLineEdit, QTextEdit,
    QProgressBar, QFileDialog, QMessageBox, QCheckBox,
    QScrollArea, QFrame, QStackedWidget, QSizePolicy,
)
from PySide6.QtCore import Qt, Signal, QObject, Slot
from PySide6.QtGui import QDragEnterEvent, QDropEvent

current_dir = os.path.dirname(os.path.abspath(__file__))
if current_dir not in sys.path:
    sys.path.insert(0, current_dir)

from main import get_converter

SUPPORTED_EXTENSIONS = [
    ".pdf", ".docx", ".hwp", ".hwpx", ".pptx", ".xlsx", ".xls", ".csv",
    ".epub", ".html", ".htm", ".odt", ".rtf", ".png", ".jpg", ".jpeg",
]

ACCENT = "#6366f1"
ACCENT_HOVER = "#4f46e5"
SUCCESS = "#22c55e"
WARNING = "#f59e0b"
ERROR = "#ef4444"

MAX_PATH_DISPLAY = 50


def get_unique_filename(filepath: Path) -> Path:
    if not filepath.exists():
        return filepath
    stem, ext = filepath.stem, filepath.suffix
    counter = 1
    while True:
        new_path = filepath.parent / f"{stem} ({counter}){ext}"
        if not new_path.exists():
            return new_path
        counter += 1


def truncate_path(path_str: str, max_len: int = MAX_PATH_DISPLAY) -> str:
    if len(path_str) <= max_len:
        return path_str
    parts = Path(path_str).parts
    if len(parts) >= 3:
        short = str(Path("...") / parts[-2] / parts[-1])
        if len(short) <= max_len:
            return short
    return "..." + path_str[-(max_len - 3):]


# ── Signals for thread-safe GUI updates ──────────────────────
class ConvertSignals(QObject):
    log = Signal(str)
    progress = Signal(float)
    status = Signal(str, str)  # text, color
    file_done = Signal(str, str)  # path, result_name
    file_error = Signal(str, str)  # path, error_msg
    folder_done = Signal(str, int, int)  # path, success, total
    converting = Signal(bool)


# ── Item Row Widget ──────────────────────────────────────────
class ItemRow(QFrame):
    remove_clicked = Signal(str)

    def __init__(self, path_str: str, icon: str = "\U0001F4C4", parent=None):
        super().__init__(parent)
        self.path_str = path_str
        self.status = "pending"
        self.setFixedHeight(36)
        self.setStyleSheet(f"""
            ItemRow {{
                background: palette(alternate-base);
                border-radius: 8px;
                margin: 1px 4px;
            }}
        """)

        layout = QHBoxLayout(self)
        layout.setContentsMargins(10, 0, 6, 0)
        layout.setSpacing(4)

        icon_label = QLabel(icon)
        icon_label.setFixedWidth(24)
        layout.addWidget(icon_label)

        self.path_label = QLabel(truncate_path(path_str))
        self.path_label.setToolTip(path_str)
        self.path_label.setSizePolicy(QSizePolicy.Expanding, QSizePolicy.Preferred)
        layout.addWidget(self.path_label)

        self.badge = QLabel("")
        self.badge.setStyleSheet("color: gray;")
        layout.addWidget(self.badge)

        remove_btn = QPushButton("\u2715")
        remove_btn.setFixedSize(28, 24)
        remove_btn.setCursor(Qt.PointingHandCursor)
        remove_btn.setStyleSheet("""
            QPushButton {
                border: none; background: transparent; color: gray;
                font-size: 13px;
            }
            QPushButton:hover { color: white; background: #ef4444; border-radius: 4px; }
        """)
        remove_btn.clicked.connect(lambda: self.remove_clicked.emit(self.path_str))
        layout.addWidget(remove_btn)

    def mark_done(self, result_name: str = ""):
        self.status = "done"
        display = result_name or "완료"
        self.badge.setText(f"\u2713 {display}")
        self.badge.setStyleSheet(f"color: {SUCCESS}; font-weight: bold;")
        self.setStyleSheet(f"""
            ItemRow {{
                background: #1b3a1b; border-radius: 8px; margin: 1px 4px;
            }}
        """)

    def mark_error(self, error_msg: str = "실패"):
        self.status = "error"
        short = error_msg[:30] + "..." if len(error_msg) > 30 else error_msg
        self.badge.setText(f"\u2717 {short}")
        self.badge.setStyleSheet(f"color: {ERROR}; font-weight: bold;")
        self.setStyleSheet(f"""
            ItemRow {{
                background: #3a1b1b; border-radius: 8px; margin: 1px 4px;
            }}
        """)

    def mark_folder_done(self, success: int, total: int):
        self.status = "done"
        if success == total:
            self.badge.setText(f"\u2713 {success}/{total} 성공")
            self.badge.setStyleSheet(f"color: {SUCCESS}; font-weight: bold;")
            self.setStyleSheet("ItemRow { background: #1b3a1b; border-radius: 8px; margin: 1px 4px; }")
        else:
            self.badge.setText(f"\u26A0 {success}/{total} 성공")
            self.badge.setStyleSheet(f"color: {WARNING}; font-weight: bold;")
            self.setStyleSheet("ItemRow { background: #3a351b; border-radius: 8px; margin: 1px 4px; }")

    def set_file_count(self, count: int):
        if count > 0:
            self.badge.setText(f"{count}개 파일")
        else:
            self.badge.setText("파일 없음")
        self.badge.setStyleSheet("color: gray;")


# ── Item List Widget (with DnD) ──────────────────────────────
class ItemListWidget(QFrame):
    items_changed = Signal()

    def __init__(self, placeholder: str = "항목을 추가하세요", icon: str = "\U0001F4C4",
                 is_folder_mode: bool = False, parent=None):
        super().__init__(parent)
        self._icon = icon
        self._is_folder_mode = is_folder_mode
        self._rows: list[ItemRow] = []

        self.setAcceptDrops(True)
        self.setStyleSheet("ItemListWidget { border: 1px solid palette(mid); border-radius: 12px; }")

        main_layout = QVBoxLayout(self)
        main_layout.setContentsMargins(0, 0, 0, 0)
        main_layout.setSpacing(0)

        # Header
        header = QWidget()
        header_layout = QHBoxLayout(header)
        header_layout.setContentsMargins(16, 8, 16, 4)

        self.count_label = QLabel("0개 항목")
        self.count_label.setStyleSheet("font-size: 12px; font-weight: bold; color: gray;")

        self.clear_btn = QPushButton("목록 비우기")
        self.clear_btn.setFixedHeight(26)
        self.clear_btn.setCursor(Qt.PointingHandCursor)
        self.clear_btn.setStyleSheet("""
            QPushButton { font-size: 11px; padding: 0 12px; border-radius: 6px;
                          background: palette(button); }
            QPushButton:hover { background: palette(mid); }
        """)
        self.clear_btn.clicked.connect(self.clear)

        # Left side placeholder for add button (added externally)
        self.header_layout = header_layout
        header_layout.addWidget(self.count_label)
        header_layout.addStretch()
        header_layout.addWidget(self.clear_btn)
        main_layout.addWidget(header)

        # Scroll area
        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.NoFrame)
        scroll.setMinimumHeight(80)
        scroll.setStyleSheet("QScrollArea { border: none; background: transparent; }")

        self._container = QWidget()
        self._container.setStyleSheet("background: transparent;")
        self._list_layout = QVBoxLayout(self._container)
        self._list_layout.setContentsMargins(4, 0, 4, 4)
        self._list_layout.setSpacing(2)
        self._list_layout.setAlignment(Qt.AlignTop)

        self._placeholder = QLabel(placeholder)
        self._placeholder.setAlignment(Qt.AlignCenter)
        self._placeholder.setStyleSheet("color: gray; padding: 20px; font-size: 12px;")
        self._list_layout.addWidget(self._placeholder)

        scroll.setWidget(self._container)
        main_layout.addWidget(scroll)

    def dragEnterEvent(self, event: QDragEnterEvent):
        if event.mimeData().hasUrls():
            event.acceptProposedAction()

    def dropEvent(self, event: QDropEvent):
        paths = []
        for url in event.mimeData().urls():
            p = url.toLocalFile()
            if self._is_folder_mode:
                if os.path.isdir(p):
                    paths.append(p)
                elif os.path.isfile(p):
                    paths.append(os.path.dirname(p))
            else:
                if os.path.isfile(p):
                    paths.append(p)
        paths = list(dict.fromkeys(paths))
        if paths:
            self.add_paths(paths)

    def add_paths(self, paths: list[str]):
        existing = {row.path_str for row in self._rows}
        added = False
        for p in paths:
            if p not in existing:
                self._add_row(p)
                existing.add(p)
                added = True
        if added:
            self._update_ui()
            self.items_changed.emit()

    def _add_row(self, path_str: str):
        self._placeholder.hide()
        row = ItemRow(path_str, self._icon, self._container)
        row.remove_clicked.connect(self._remove_row)
        self._list_layout.addWidget(row)
        self._rows.append(row)

    def _remove_row(self, path_str: str):
        for row in self._rows:
            if row.path_str == path_str:
                self._list_layout.removeWidget(row)
                row.deleteLater()
                self._rows.remove(row)
                break
        self._update_ui()
        self.items_changed.emit()

    def clear(self):
        for row in self._rows:
            self._list_layout.removeWidget(row)
            row.deleteLater()
        self._rows.clear()
        self._update_ui()
        self.items_changed.emit()

    def _update_ui(self):
        if not self._rows:
            self._placeholder.show()
        else:
            self._placeholder.hide()
        done = sum(1 for r in self._rows if r.status == "done")
        n = len(self._rows)
        if done > 0:
            self.count_label.setText(f"{n}개 항목 (완료: {done})")
        else:
            self.count_label.setText(f"{n}개 항목")

    def get_pending(self) -> list[ItemRow]:
        return [r for r in self._rows if r.status == "pending"]

    def get_all(self) -> list[ItemRow]:
        return list(self._rows)

    def has_pending(self) -> bool:
        return any(r.status == "pending" for r in self._rows)

    def find_row(self, path_str: str) -> Optional[ItemRow]:
        for r in self._rows:
            if r.path_str == path_str:
                return r
        return None


# ── Sidebar Button ───────────────────────────────────────────
class SidebarButton(QPushButton):
    def __init__(self, text: str, icon: str = "", parent=None):
        super().__init__(f"  {icon}  {text}", parent)
        self.setFixedHeight(44)
        self.setCursor(Qt.PointingHandCursor)
        self.setStyleSheet(self._style(False))
        self._active = False

    def set_active(self, active: bool):
        self._active = active
        self.setStyleSheet(self._style(active))

    def _style(self, active: bool) -> str:
        if active:
            return f"""
                QPushButton {{
                    background: {ACCENT}; color: white; border: none;
                    border-radius: 10px; text-align: left; padding-left: 12px;
                    font-size: 14px;
                }}
                QPushButton:hover {{ background: {ACCENT_HOVER}; }}
            """
        return """
            QPushButton {
                background: transparent; color: palette(text); border: none;
                border-radius: 10px; text-align: left; padding-left: 12px;
                font-size: 14px;
            }
            QPushButton:hover { background: palette(mid); }
        """


# ── Main Window ──────────────────────────────────────────────
class N2MDWindow(QMainWindow):
    def __init__(self):
        super().__init__()
        self.setWindowTitle("n2md - Nothing to Markdown")
        self._converting = False
        self._signals = ConvertSignals()
        self._connect_signals()
        self._setup_ui()
        self._center_window()

    def _center_window(self):
        screen = QApplication.primaryScreen().geometry()
        w = max(int(screen.width() * 0.5), 900)
        h = max(int(screen.height() * 0.7), 650)
        self.setMinimumSize(850, 600)
        self.resize(w, h)
        x = (screen.width() - w) // 2
        y = (screen.height() - h) // 2
        self.move(x, y)

    def _connect_signals(self):
        self._signals.log.connect(self._on_log)
        self._signals.progress.connect(self._on_progress)
        self._signals.status.connect(self._on_status)
        self._signals.file_done.connect(self._on_file_done)
        self._signals.file_error.connect(self._on_file_error)
        self._signals.folder_done.connect(self._on_folder_done)
        self._signals.converting.connect(self._on_converting)

    def _setup_ui(self):
        central = QWidget()
        self.setCentralWidget(central)
        root_layout = QHBoxLayout(central)
        root_layout.setContentsMargins(0, 0, 0, 0)
        root_layout.setSpacing(0)

        # Sidebar
        self._build_sidebar(root_layout)

        # Right side
        right = QWidget()
        right_layout = QVBoxLayout(right)
        right_layout.setContentsMargins(0, 0, 0, 0)
        right_layout.setSpacing(0)

        # Stacked pages
        self.stack = QStackedWidget()
        self._build_single_page()
        self._build_folder_page()
        right_layout.addWidget(self.stack, stretch=3)

        # Log area
        self._build_log_area(right_layout)

        # Status bar
        self._build_status_bar(right_layout)

        root_layout.addWidget(right, stretch=1)

    # ── Sidebar ──────────────────────────────────────────────
    def _build_sidebar(self, parent_layout):
        sidebar = QFrame()
        sidebar.setFixedWidth(220)
        sidebar.setStyleSheet("""
            QFrame { background: palette(window); border-right: 1px solid palette(mid); }
        """)

        layout = QVBoxLayout(sidebar)
        layout.setContentsMargins(16, 24, 16, 20)
        layout.setSpacing(0)

        # Logo
        title = QLabel("n2md")
        title.setStyleSheet(f"font-size: 26px; font-weight: bold; color: {ACCENT}; border: none;")
        layout.addWidget(title)
        subtitle = QLabel("Nothing to Markdown")
        subtitle.setStyleSheet("font-size: 11px; color: gray; border: none;")
        layout.addWidget(subtitle)

        layout.addSpacing(16)

        # Separator
        sep = QFrame()
        sep.setFrameShape(QFrame.HLine)
        sep.setStyleSheet("border: none; background: palette(mid); max-height: 1px;")
        layout.addWidget(sep)
        layout.addSpacing(16)

        mode_label = QLabel("변환 모드")
        mode_label.setStyleSheet("font-size: 11px; font-weight: bold; color: gray; border: none;")
        layout.addWidget(mode_label)
        layout.addSpacing(8)

        self.nav_buttons = {}
        self.nav_buttons["single"] = SidebarButton("단일 파일", "\U0001F4C4")
        self.nav_buttons["single"].set_active(True)
        self.nav_buttons["single"].clicked.connect(lambda: self._show_page("single"))
        layout.addWidget(self.nav_buttons["single"])
        layout.addSpacing(3)

        self.nav_buttons["folder"] = SidebarButton("폴더 일괄", "\U0001F4C1")
        self.nav_buttons["folder"].clicked.connect(lambda: self._show_page("folder"))
        layout.addWidget(self.nav_buttons["folder"])

        layout.addStretch()

        # Version
        ver_label = QLabel("v0.1.0")
        ver_label.setStyleSheet("font-size: 10px; color: gray; border: none;")
        ver_label.setAlignment(Qt.AlignCenter)
        layout.addWidget(ver_label)

        parent_layout.addWidget(sidebar)

    def _show_page(self, name: str):
        idx = 0 if name == "single" else 1
        self.stack.setCurrentIndex(idx)
        for key, btn in self.nav_buttons.items():
            btn.set_active(key == name)

    # ── Single File Page ─────────────────────────────────────
    def _build_single_page(self):
        page = QWidget()
        layout = QVBoxLayout(page)
        layout.setContentsMargins(20, 10, 20, 5)
        layout.setSpacing(4)

        # Header
        header = QLabel("단일 파일 변환")
        header.setStyleSheet("font-size: 20px; font-weight: bold;")
        layout.addWidget(header)

        # File list
        self.file_list = ItemListWidget(
            placeholder="파일을 추가하거나 드래그 앤 드롭 하세요",
            icon="\U0001F4C4", is_folder_mode=False
        )

        # Add "파일 추가" button to file_list header
        add_btn = QPushButton("파일 추가")
        add_btn.setFixedHeight(26)
        add_btn.setCursor(Qt.PointingHandCursor)
        add_btn.setStyleSheet(f"""
            QPushButton {{ font-size: 11px; padding: 0 12px; border-radius: 6px;
                          background: {ACCENT}; color: white; }}
            QPushButton:hover {{ background: {ACCENT_HOVER}; }}
        """)
        add_btn.clicked.connect(self._browse_single_input)
        self.file_list.header_layout.insertWidget(0, add_btn)

        layout.addWidget(self.file_list, stretch=1)

        # Output dir
        out_frame = QFrame()
        out_frame.setStyleSheet("QFrame { border: 1px solid palette(mid); border-radius: 12px; }")
        out_layout = QHBoxLayout(out_frame)
        out_layout.setContentsMargins(20, 8, 20, 8)

        out_layout.addWidget(QLabel("저장 폴더"))
        self.single_output_edit = QLineEdit()
        self.single_output_edit.setPlaceholderText("(선택) 비워두면 원본 파일 위치에 저장")
        self.single_output_edit.setStyleSheet("border: 1px solid palette(mid); border-radius: 8px; padding: 4px 8px;")
        out_layout.addWidget(self.single_output_edit, stretch=1)

        browse_btn = QPushButton("찾아보기")
        browse_btn.setFixedSize(90, 32)
        browse_btn.setCursor(Qt.PointingHandCursor)
        browse_btn.setStyleSheet(f"""
            QPushButton {{ background: {ACCENT}; color: white; border-radius: 8px; }}
            QPushButton:hover {{ background: {ACCENT_HOVER}; }}
        """)
        browse_btn.clicked.connect(self._browse_single_output)
        out_layout.addWidget(browse_btn)
        layout.addWidget(out_frame)

        # Convert button
        self.single_convert_btn = QPushButton("변환 시작")
        self.single_convert_btn.setFixedHeight(36)
        self.single_convert_btn.setCursor(Qt.PointingHandCursor)
        self.single_convert_btn.setStyleSheet(f"""
            QPushButton {{
                background: {ACCENT}; color: white; border-radius: 10px;
                font-size: 15px; font-weight: bold;
            }}
            QPushButton:hover {{ background: {ACCENT_HOVER}; }}
            QPushButton:disabled {{ background: gray; }}
        """)
        self.single_convert_btn.clicked.connect(self._run_single_conversion)
        layout.addWidget(self.single_convert_btn)

        self.stack.addWidget(page)

    # ── Folder Page ──────────────────────────────────────────
    def _build_folder_page(self):
        page = QWidget()
        layout = QVBoxLayout(page)
        layout.setContentsMargins(20, 10, 20, 5)
        layout.setSpacing(4)

        header = QLabel("폴더 일괄 변환")
        header.setStyleSheet("font-size: 20px; font-weight: bold;")
        layout.addWidget(header)

        # Folder list
        self.folder_list = ItemListWidget(
            placeholder="폴더 또는 파일을 드래그 앤 드롭 하세요 (파일은 폴더로 자동 변환)",
            icon="\U0001F4C1", is_folder_mode=True
        )
        self.folder_list.items_changed.connect(self._scan_folder_files)

        # Add buttons to folder_list header
        add_btn = QPushButton("폴더 추가")
        add_btn.setFixedHeight(26)
        add_btn.setCursor(Qt.PointingHandCursor)
        add_btn.setStyleSheet(f"""
            QPushButton {{ font-size: 11px; padding: 0 12px; border-radius: 6px;
                          background: {ACCENT}; color: white; }}
            QPushButton:hover {{ background: {ACCENT_HOVER}; }}
        """)
        add_btn.clicked.connect(self._browse_folder_input)

        self.include_subfolders = QCheckBox("하위 폴더")
        self.include_subfolders.setStyleSheet("font-size: 11px;")

        self.folder_list.header_layout.insertWidget(0, add_btn)
        self.folder_list.header_layout.insertWidget(1, self.include_subfolders)
        layout.addWidget(self.folder_list)

        # Extension selection
        ext_frame = QFrame()
        ext_frame.setStyleSheet("QFrame { border: 1px solid palette(mid); border-radius: 12px; }")
        ext_layout = QVBoxLayout(ext_frame)
        ext_layout.setContentsMargins(20, 8, 20, 8)

        ext_header = QHBoxLayout()
        ext_header.addWidget(QLabel("변환할 확장자"))
        ext_header.addStretch()

        for text, slot in [("전체 선택", self._select_all_exts),
                           ("전체 해제", self._deselect_all_exts),
                           ("선택 반전", self._invert_ext_selection)]:
            btn = QPushButton(text)
            btn.setFixedHeight(26)
            btn.setCursor(Qt.PointingHandCursor)
            btn.setStyleSheet("""
                QPushButton { font-size: 11px; padding: 0 10px; border-radius: 6px;
                              background: palette(button); }
                QPushButton:hover { background: palette(mid); }
            """)
            btn.clicked.connect(slot)
            ext_header.addWidget(btn)
        ext_layout.addLayout(ext_header)

        ext_grid = QGridLayout()
        ext_grid.setSpacing(6)
        self.ext_checkboxes: dict[str, QCheckBox] = {}
        cols = 6
        for i, ext in enumerate(SUPPORTED_EXTENSIONS):
            cb = QCheckBox(ext)
            cb.setChecked(True)
            cb.setStyleSheet("font-size: 12px;")
            self.ext_checkboxes[ext] = cb
            ext_grid.addWidget(cb, i // cols, i % cols)
        ext_layout.addLayout(ext_grid)
        layout.addWidget(ext_frame)

        # Output dir
        out_frame = QFrame()
        out_frame.setStyleSheet("QFrame { border: 1px solid palette(mid); border-radius: 12px; }")
        out_layout = QHBoxLayout(out_frame)
        out_layout.setContentsMargins(20, 8, 20, 8)

        out_layout.addWidget(QLabel("저장 폴더"))
        self.folder_output_edit = QLineEdit()
        self.folder_output_edit.setPlaceholderText("(선택) 비워두면 입력 폴더에 저장")
        self.folder_output_edit.setStyleSheet("border: 1px solid palette(mid); border-radius: 8px; padding: 4px 8px;")
        out_layout.addWidget(self.folder_output_edit, stretch=1)

        browse_btn = QPushButton("찾아보기")
        browse_btn.setFixedSize(90, 32)
        browse_btn.setCursor(Qt.PointingHandCursor)
        browse_btn.setStyleSheet(f"""
            QPushButton {{ background: {ACCENT}; color: white; border-radius: 8px; }}
            QPushButton:hover {{ background: {ACCENT_HOVER}; }}
        """)
        browse_btn.clicked.connect(self._browse_folder_output)
        out_layout.addWidget(browse_btn)
        layout.addWidget(out_frame)

        # Convert button
        self.folder_convert_btn = QPushButton("일괄 변환 시작")
        self.folder_convert_btn.setFixedHeight(36)
        self.folder_convert_btn.setCursor(Qt.PointingHandCursor)
        self.folder_convert_btn.setStyleSheet(f"""
            QPushButton {{
                background: {ACCENT}; color: white; border-radius: 10px;
                font-size: 15px; font-weight: bold;
            }}
            QPushButton:hover {{ background: {ACCENT_HOVER}; }}
            QPushButton:disabled {{ background: gray; }}
        """)
        self.folder_convert_btn.clicked.connect(self._run_folder_conversion)
        layout.addWidget(self.folder_convert_btn)

        self.stack.addWidget(page)

    # ── Log Area ─────────────────────────────────────────────
    def _build_log_area(self, parent_layout):
        log_frame = QFrame()
        log_frame.setStyleSheet("QFrame { border: 1px solid palette(mid); border-radius: 12px; }")
        log_layout = QVBoxLayout(log_frame)
        log_layout.setContentsMargins(16, 6, 16, 6)
        log_layout.setSpacing(2)

        log_header = QHBoxLayout()
        log_header.addWidget(QLabel("진행 상황"))
        log_header.addStretch()

        clear_log_btn = QPushButton("로그 지우기")
        clear_log_btn.setFixedHeight(26)
        clear_log_btn.setCursor(Qt.PointingHandCursor)
        clear_log_btn.setStyleSheet("""
            QPushButton { font-size: 11px; padding: 0 12px; border-radius: 6px;
                          background: palette(button); }
            QPushButton:hover { background: palette(mid); }
        """)
        clear_log_btn.clicked.connect(self._clear_log)
        log_header.addWidget(clear_log_btn)
        log_layout.addLayout(log_header)

        self.progress_bar = QProgressBar()
        self.progress_bar.setFixedHeight(6)
        self.progress_bar.setTextVisible(False)
        self.progress_bar.setRange(0, 1000)
        self.progress_bar.setValue(0)
        self.progress_bar.setStyleSheet(f"""
            QProgressBar {{
                border: none; border-radius: 3px; background: palette(mid);
            }}
            QProgressBar::chunk {{
                border-radius: 3px; background: {ACCENT};
            }}
        """)
        log_layout.addWidget(self.progress_bar)

        self.log_text = QTextEdit()
        self.log_text.setReadOnly(True)
        self.log_text.setMinimumHeight(70)
        font_family = "Consolas" if platform.system() == "Windows" else "monospace"
        self.log_text.setStyleSheet(f"""
            QTextEdit {{
                border: none; background: transparent;
                font-family: {font_family}; font-size: 12px;
            }}
        """)
        log_layout.addWidget(self.log_text)

        parent_layout.addWidget(log_frame, stretch=1)

    # ── Status Bar ───────────────────────────────────────────
    def _build_status_bar(self, parent_layout):
        status_frame = QFrame()
        status_frame.setFixedHeight(28)
        status_frame.setStyleSheet("QFrame { border-top: 1px solid palette(mid); }")
        status_layout = QHBoxLayout(status_frame)
        status_layout.setContentsMargins(16, 0, 16, 0)

        self.status_label = QLabel("준비됨")
        self.status_label.setStyleSheet("font-size: 11px; color: gray; border: none;")
        status_layout.addWidget(self.status_label)
        status_layout.addStretch()

        dnd_label = QLabel("드래그 앤 드롭 지원")
        dnd_label.setStyleSheet(f"font-size: 11px; color: {SUCCESS}; border: none;")
        status_layout.addWidget(dnd_label)

        parent_layout.addWidget(status_frame)

    # ── Signal Handlers (thread-safe) ────────────────────────
    @Slot(str)
    def _on_log(self, msg: str):
        self.log_text.append(msg)

    @Slot(float)
    def _on_progress(self, value: float):
        self.progress_bar.setValue(int(value * 1000))

    @Slot(str, str)
    def _on_status(self, text: str, color: str):
        self.status_label.setText(text)
        self.status_label.setStyleSheet(f"font-size: 11px; color: {color or 'gray'}; border: none;")

    @Slot(str, str)
    def _on_file_done(self, path: str, result_name: str):
        row = self.file_list.find_row(path)
        if row:
            row.mark_done(result_name)
        self.file_list._update_ui()

    @Slot(str, str)
    def _on_file_error(self, path: str, error_msg: str):
        row = self.file_list.find_row(path)
        if row:
            row.mark_error(error_msg)

    @Slot(str, int, int)
    def _on_folder_done(self, path: str, success: int, total: int):
        row = self.folder_list.find_row(path)
        if row:
            row.mark_folder_done(success, total)
        self.folder_list._update_ui()

    @Slot(bool)
    def _on_converting(self, converting: bool):
        self._converting = converting
        self.single_convert_btn.setEnabled(not converting)
        self.folder_convert_btn.setEnabled(not converting)
        if converting:
            self.progress_bar.setRange(0, 0)  # indeterminate
        else:
            self.progress_bar.setRange(0, 1000)

    # ── Browse Dialogs ───────────────────────────────────────
    def _browse_single_input(self):
        ext_filter = "지원하는 모든 파일 (" + " ".join(f"*{e}" for e in SUPPORTED_EXTENSIONS) + ")"
        files, _ = QFileDialog.getOpenFileNames(self, "변환할 문서 파일 선택", "", f"{ext_filter};;모든 파일 (*)")
        if files:
            self.file_list.add_paths(files)

    def _browse_single_output(self):
        folder = QFileDialog.getExistingDirectory(self, "마크다운을 저장할 폴더 선택")
        if folder:
            self.single_output_edit.setText(folder)

    def _browse_folder_input(self):
        folder = QFileDialog.getExistingDirectory(self, "변환할 문서들이 있는 폴더 선택")
        if folder:
            self.folder_list.add_paths([folder])

    def _browse_folder_output(self):
        folder = QFileDialog.getExistingDirectory(self, "마크다운을 저장할 폴더 선택")
        if folder:
            self.folder_output_edit.setText(folder)

    # ── Extension Selection ──────────────────────────────────
    def _select_all_exts(self):
        for cb in self.ext_checkboxes.values():
            cb.setChecked(True)

    def _deselect_all_exts(self):
        for cb in self.ext_checkboxes.values():
            cb.setChecked(False)

    def _invert_ext_selection(self):
        for cb in self.ext_checkboxes.values():
            cb.setChecked(not cb.isChecked())

    # ── Folder Scan ──────────────────────────────────────────
    def _scan_folder_files(self):
        selected_exts = [ext for ext, cb in self.ext_checkboxes.items() if cb.isChecked()]
        for row in self.folder_list.get_all():
            if row.status != "pending":
                continue
            folder = Path(row.path_str)
            if not folder.exists() or not folder.is_dir():
                continue
            count = 0
            if self.include_subfolders.isChecked():
                for ext in selected_exts:
                    count += len(list(folder.rglob(f"*{ext}")))
            else:
                for f in folder.iterdir():
                    if f.is_file() and f.suffix.lower() in selected_exts:
                        count += 1
            row.set_file_count(count)

    # ── Log helpers ──────────────────────────────────────────
    def _clear_log(self):
        self.log_text.clear()
        self.progress_bar.setValue(0)
        self.status_label.setText("준비됨")
        self.status_label.setStyleSheet("font-size: 11px; color: gray; border: none;")

    # ── Conversion Logic ─────────────────────────────────────
    def _convert_file(self, input_path: Path, output_dir: Path,
                      base_input_dir: Optional[Path] = None) -> tuple[bool, Optional[str], Optional[str]]:
        ext = input_path.suffix.lower()
        converter = get_converter(ext)
        if not converter:
            return False, None, f"지원하지 않는 확장자: {ext}"
        try:
            markdown_output = converter.convert(input_path)
            target_dir = output_dir
            if base_input_dir and self.include_subfolders.isChecked():
                try:
                    rel_path = input_path.parent.relative_to(base_input_dir)
                    target_dir = output_dir / rel_path
                    target_dir.mkdir(parents=True, exist_ok=True)
                except ValueError:
                    pass
            target_md_path = target_dir / f"{input_path.stem}.md"
            target_md_path = get_unique_filename(target_md_path)
            with open(target_md_path, "w", encoding="utf-8") as f:
                f.write(markdown_output)
            return True, target_md_path.name, None
        except Exception as e:
            return False, None, str(e)

    def _run_single_conversion(self):
        if self._converting:
            return
        pending = self.file_list.get_pending()
        if not pending:
            if self.file_list.get_all():
                QMessageBox.information(self, "알림", "모든 파일이 이미 변환되었습니다.\n목록을 비우고 새 파일을 추가하세요.")
            else:
                QMessageBox.warning(self, "입력 필요", "변환할 파일을 추가해주세요.")
            return

        output_dir_str = self.single_output_edit.text()
        paths = [(r.path_str,) for r in pending]

        def task():
            sig = self._signals
            sig.converting.emit(True)
            sig.status.emit("변환 중...", ACCENT)
            sig.log.emit(f"\n{'─' * 40}")
            sig.log.emit(f"파일 변환 시작 (총 {len(paths)}개)")
            sig.log.emit(f"{'─' * 40}")

            success_count = 0
            for i, (p,) in enumerate(paths):
                input_path = Path(p)
                if not input_path.exists():
                    sig.file_error.emit(p, "파일 없음")
                    sig.log.emit(f"  [건너뜀] 파일 없음: {input_path.name}")
                    continue

                output_dir = Path(output_dir_str) if output_dir_str else input_path.parent
                sig.log.emit(f"  변환 중: {input_path.name}")

                ok, out_name, err = self._convert_file(input_path, output_dir)
                if ok:
                    sig.file_done.emit(p, out_name or "")
                    sig.log.emit(f"  \u2713 {out_name}")
                    success_count += 1
                else:
                    sig.file_error.emit(p, err or "알 수 없는 오류")
                    sig.log.emit(f"  \u2717 {input_path.name}: {err}")

                sig.progress.emit((i + 1) / len(paths))

            sig.log.emit(f"\n완료! (성공: {success_count}/{len(paths)})")
            color = SUCCESS if success_count == len(paths) else WARNING
            sig.status.emit(f"변환 완료 - 성공: {success_count}/{len(paths)}", color)
            sig.converting.emit(False)

        threading.Thread(target=task, daemon=True).start()

    def _run_folder_conversion(self):
        if self._converting:
            return
        pending = self.folder_list.get_pending()
        if not pending:
            if self.folder_list.get_all():
                QMessageBox.information(self, "알림", "모든 폴더가 이미 변환되었습니다.\n목록을 비우고 새 폴더를 추가하세요.")
            else:
                QMessageBox.warning(self, "입력 필요", "변환할 폴더를 추가해주세요.")
            return

        selected_exts = [ext for ext, cb in self.ext_checkboxes.items() if cb.isChecked()]
        if not selected_exts:
            QMessageBox.warning(self, "선택 필요", "변환할 확장자를 하나 이상 선택해주세요.")
            return

        output_folder_str = self.folder_output_edit.text()
        folder_paths = [(r.path_str,) for r in pending]

        def task():
            sig = self._signals
            sig.converting.emit(True)
            sig.status.emit("일괄 변환 중...", ACCENT)
            sig.log.emit(f"\n{'─' * 40}")
            sig.log.emit(f"폴더 일괄 변환 시작 (총 {len(folder_paths)}개 폴더)")
            sig.log.emit(f"{'─' * 40}")

            total_success = 0
            total_files = 0

            for (folder_path,) in folder_paths:
                input_dir = Path(folder_path)
                if not input_dir.exists() or not input_dir.is_dir():
                    sig.folder_done.emit(folder_path, 0, 0)
                    continue

                sig.log.emit(f"\n[폴더] {truncate_path(str(input_dir))}")
                output_dir = Path(output_folder_str) if output_folder_str else input_dir

                files = []
                if self.include_subfolders.isChecked():
                    for ext in selected_exts:
                        for f in input_dir.rglob(f"*{ext}"):
                            if f.is_file():
                                files.append(f)
                else:
                    for f in input_dir.iterdir():
                        if f.is_file() and f.suffix.lower() in selected_exts:
                            files.append(f)

                if not files:
                    sig.folder_done.emit(folder_path, 0, 0)
                    sig.log.emit("  파일 없음")
                    continue

                total_files += len(files)
                sig.log.emit(f"  {len(files)}개 파일 발견")

                success = 0
                for i, f in enumerate(files):
                    sig.log.emit(f"  변환 중: {f.name}")
                    ok, out_name, err = self._convert_file(f, output_dir, base_input_dir=input_dir)
                    if ok:
                        sig.log.emit(f"    \u2713 {out_name}")
                        success += 1
                        total_success += 1
                    else:
                        sig.log.emit(f"    \u2717 {f.name}: {err}")
                    sig.progress.emit((i + 1) / len(files))

                sig.folder_done.emit(folder_path, success, len(files))

            sig.log.emit(f"\n전체 완료! (총 성공: {total_success}/{total_files})")
            color = SUCCESS if total_success == total_files else WARNING
            sig.status.emit(f"일괄 변환 완료 - 성공: {total_success}/{total_files}", color)
            sig.converting.emit(False)

        threading.Thread(target=task, daemon=True).start()


def main():
    app = QApplication(sys.argv)
    app.setApplicationName("n2md")
    app.setApplicationDisplayName("n2md - Nothing to Markdown")
    window = N2MDWindow()
    window.show()
    sys.exit(app.exec())


if __name__ == "__main__":
    main()
