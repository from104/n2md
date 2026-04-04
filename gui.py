import customtkinter as ctk
from tkinter import filedialog, messagebox
from typing import Optional
import threading
import os
import sys
import platform
from pathlib import Path

try:
    from tkinterdnd2 import TkinterDnD, DND_FILES
    DND_SUPPORTED = True
except ImportError:
    DND_SUPPORTED = False

current_dir = os.path.dirname(os.path.abspath(__file__))
if current_dir not in sys.path:
    sys.path.insert(0, current_dir)

try:
    from main import get_converter
except ImportError:
    messagebox.showerror("의존성 오류", "main.py 파일을 찾을 수 없거나 임포트할 수 없습니다.")
    sys.exit(1)

SUPPORTED_EXTENSIONS = [
    ".pdf", ".docx", ".hwp", ".hwpx", ".pptx", ".xlsx", ".xls", ".csv",
    ".epub", ".html", ".htm", ".odt", ".rtf", ".png", ".jpg", ".jpeg"
]

COLORS = {
    "accent": "#6366f1",
    "accent_hover": "#4f46e5",
    "success": "#22c55e",
    "warning": "#f59e0b",
    "error": "#ef4444",
}

MAX_PATH_DISPLAY = 45


def get_unique_filename(filepath: Path) -> Path:
    if not filepath.exists():
        return filepath
    directory = filepath.parent
    stem = filepath.stem
    ext = filepath.suffix
    counter = 1
    while True:
        new_name = f"{stem} ({counter}){ext}"
        new_path = directory / new_name
        if not new_path.exists():
            return new_path
        counter += 1


def truncate_path(path_str: str, max_len: int = MAX_PATH_DISPLAY) -> str:
    if len(path_str) <= max_len:
        return path_str
    p = Path(path_str)
    name = p.name
    parent = str(p.parent)
    # Keep the last folder + filename
    parts = p.parts
    if len(parts) >= 3:
        short = str(Path("...") / parts[-2] / parts[-1])
        if len(short) <= max_len:
            return short
    return "..." + path_str[-(max_len - 3):]


def get_system_theme():
    system = platform.system()
    if system == "Windows":
        try:
            import winreg
            key = winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            value, _ = winreg.QueryValueEx(key, "AppsUseLightTheme")
            return "light" if value == 1 else "dark"
        except Exception:
            return "dark"
    elif system == "Linux":
        try:
            import subprocess
            res = subprocess.run(["gsettings", "get", "org.gnome.desktop.interface", "color-scheme"], capture_output=True, text=True)
            if res.returncode == 0:
                return "dark" if "dark" in res.stdout.lower() else "light"
        except Exception:
            pass
    return "dark"


class CTkDnDRoot(ctk.CTk, TkinterDnD.DnDWrapper if DND_SUPPORTED else object):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        if DND_SUPPORTED:
            try:
                self.TkdndVersion = TkinterDnD._require(self)
            except Exception:
                pass


# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# ItemListBox: 파일/폴더 목록을 리스트로 표시하는 위젯
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
class ItemListBox(ctk.CTkFrame):
    """
    Scrollable list of file/folder items with:
    - Truncated path display
    - Status badge (pending / done / error)
    - Remove button per item
    - Clear all button
    """

    # status: "pending" | "done" | "error"
    # result_name: output filename (for done items)
    # extra: dict for folder mode (file_count, success_count)

    def __init__(self, master, placeholder="항목을 추가하세요", icon="\U0001F4C4",
                 is_folder_mode=False, on_change=None, **kwargs):
        super().__init__(master, corner_radius=12, **kwargs)
        self._items = []  # list of dicts: {path, status, result_name, extra, row_frame}
        self._placeholder = placeholder
        self._icon = icon
        self._is_folder_mode = is_folder_mode
        self._on_change = on_change

        # Header
        self.header = ctk.CTkFrame(self, fg_color="transparent")
        self.header.pack(fill="x", padx=16, pady=(8, 2))

        self._count_label = ctk.CTkLabel(
            self.header, text="0개 항목",
            font=ctk.CTkFont(size=12, weight="bold"),
            text_color=("gray40", "gray60")
        )
        self._count_label.pack(side="left")

        self._clear_btn = ctk.CTkButton(
            self.header, text="목록 비우기", width=80, height=26,
            corner_radius=6, font=ctk.CTkFont(size=11),
            fg_color=("gray80", "gray30"),
            hover_color=("gray70", "gray40"),
            text_color=("gray20", "gray90"),
            command=self.clear
        )
        self._clear_btn.pack(side="right")

        # Scrollable list area
        self._scroll = ctk.CTkScrollableFrame(self, fg_color="transparent", height=80)
        self._scroll.pack(fill="both", expand=True, padx=8, pady=(0, 4))

        # Placeholder
        self._placeholder_label = ctk.CTkLabel(
            self._scroll, text=placeholder,
            font=ctk.CTkFont(size=12),
            text_color=("gray50", "gray55")
        )
        self._placeholder_label.pack(pady=20)

        # DnD on the scroll area
        if DND_SUPPORTED:
            try:
                self._scroll.drop_target_register(DND_FILES)
                self._scroll.dnd_bind('<<Drop>>', self._on_dnd_drop)
                self._placeholder_label.drop_target_register(DND_FILES)
                self._placeholder_label.dnd_bind('<<Drop>>', self._on_dnd_drop)
            except Exception:
                pass

    def _on_dnd_drop(self, event):
        root = self.winfo_toplevel()
        files = root.tk.splitlist(event.data)
        paths = [f.strip('{}') for f in files]
        if self._is_folder_mode:
            resolved = []
            for p in paths:
                if os.path.isdir(p):
                    resolved.append(p)
                elif os.path.isfile(p):
                    resolved.append(os.path.dirname(p))
            paths = list(dict.fromkeys(resolved))
        self.add_paths(paths)

    def add_paths(self, paths):
        existing = {item["path"] for item in self._items}
        added = False
        for p in paths:
            p_str = str(p)
            if p_str not in existing:
                self._add_item(p_str)
                existing.add(p_str)
                added = True
        if added:
            self._update_placeholder()
            self._update_count()
            if self._on_change:
                self._on_change()

    def _add_item(self, path_str):
        # Hide placeholder
        self._placeholder_label.pack_forget()

        row = ctk.CTkFrame(self._scroll, fg_color=("gray92", "gray18"), corner_radius=8, height=36)
        row.pack(fill="x", pady=2, padx=4)
        row.pack_propagate(False)

        # Icon
        ctk.CTkLabel(
            row, text=self._icon, width=24,
            font=ctk.CTkFont(size=14)
        ).pack(side="left", padx=(10, 4))

        # Path text (truncated)
        display = truncate_path(path_str)
        path_label = ctk.CTkLabel(
            row, text=display,
            font=ctk.CTkFont(size=12),
            anchor="w"
        )
        path_label.pack(side="left", fill="x", expand=True, padx=(0, 5))

        # Status badge
        badge = ctk.CTkLabel(
            row, text="",
            font=ctk.CTkFont(size=11),
            text_color=("gray50", "gray55"),
            width=0
        )
        badge.pack(side="right", padx=(0, 4))

        # Remove button
        remove_btn = ctk.CTkButton(
            row, text="\u2715", width=28, height=24,
            corner_radius=4, font=ctk.CTkFont(size=12),
            fg_color="transparent",
            hover_color=("gray80", "gray30"),
            text_color=("gray40", "gray60"),
            command=lambda: self._remove_item(path_str)
        )
        remove_btn.pack(side="right", padx=(0, 6))

        item = {
            "path": path_str,
            "status": "pending",
            "result_name": None,
            "extra": {},
            "row_frame": row,
            "path_label": path_label,
            "badge": badge,
            "remove_btn": remove_btn,
        }
        self._items.append(item)

    def _remove_item(self, path_str):
        for item in self._items:
            if item["path"] == path_str:
                item["row_frame"].destroy()
                self._items.remove(item)
                break
        self._update_placeholder()
        self._update_count()
        if self._on_change:
            self._on_change()

    def clear(self):
        for item in self._items:
            item["row_frame"].destroy()
        self._items.clear()
        self._update_placeholder()
        self._update_count()
        if self._on_change:
            self._on_change()

    def _update_placeholder(self):
        if not self._items:
            self._placeholder_label.pack(pady=20)
        else:
            self._placeholder_label.pack_forget()

    def _update_count(self):
        n = len(self._items)
        done = sum(1 for it in self._items if it["status"] == "done")
        if done > 0:
            self._count_label.configure(text=f"{n}개 항목 (완료: {done})")
        else:
            self._count_label.configure(text=f"{n}개 항목")

    def mark_done(self, path_str, result_name=None):
        for item in self._items:
            if item["path"] == path_str:
                item["status"] = "done"
                item["result_name"] = result_name
                display = result_name or "완료"
                item["badge"].configure(
                    text=f"\u2713 {display}",
                    text_color=COLORS["success"]
                )
                item["row_frame"].configure(fg_color=("#e8f5e9", "#1b3a1b"))
                break
        self._update_count()

    def mark_error(self, path_str, error_msg="실패"):
        for item in self._items:
            if item["path"] == path_str:
                item["status"] = "error"
                short_err = error_msg[:30] + "..." if len(error_msg) > 30 else error_msg
                item["badge"].configure(
                    text=f"\u2717 {short_err}",
                    text_color=COLORS["error"]
                )
                item["row_frame"].configure(fg_color=("#fbe9e7", "#3a1b1b"))
                break

    def mark_folder_done(self, path_str, success_count, total_count):
        for item in self._items:
            if item["path"] == path_str:
                item["status"] = "done"
                item["extra"]["success_count"] = success_count
                item["extra"]["file_count"] = total_count
                if success_count == total_count:
                    item["badge"].configure(
                        text=f"\u2713 {success_count}/{total_count} 성공",
                        text_color=COLORS["success"]
                    )
                    item["row_frame"].configure(fg_color=("#e8f5e9", "#1b3a1b"))
                else:
                    item["badge"].configure(
                        text=f"\u26A0 {success_count}/{total_count} 성공",
                        text_color=COLORS["warning"]
                    )
                    item["row_frame"].configure(fg_color=("#fff8e1", "#3a351b"))
                break
        self._update_count()

    def set_folder_file_count(self, path_str, count):
        for item in self._items:
            if item["path"] == path_str:
                item["extra"]["file_count"] = count
                if count > 0:
                    item["badge"].configure(
                        text=f"{count}개 파일",
                        text_color=("gray40", "gray60")
                    )
                else:
                    item["badge"].configure(
                        text="파일 없음",
                        text_color=("gray50", "gray55")
                    )
                break

    def get_pending_items(self):
        return [item for item in self._items if item["status"] == "pending"]

    def get_all_items(self):
        return list(self._items)

    def has_pending(self):
        return any(item["status"] == "pending" for item in self._items)


# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# DropZone
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
class DropZone(ctk.CTkFrame):
    def __init__(self, master, text="여기에 파일을 드래그 앤 드롭 하세요", on_drop=None, **kwargs):
        super().__init__(master, **kwargs)
        self.on_drop_callback = on_drop
        self.configure(corner_radius=12, border_width=2, border_color=COLORS["accent"])

        self.text_label = ctk.CTkLabel(
            self, text=text,
            font=ctk.CTkFont(size=13, weight="bold"),
            text_color=("gray40", "gray70")
        )
        self.text_label.pack(pady=18)

        self.sub_label = ctk.CTkLabel(
            self, text="또는 찾아보기 버튼을 사용하세요",
            font=ctk.CTkFont(size=11),
            text_color=("gray50", "gray55")
        )
        self.sub_label.pack(pady=(0, 18))

        if DND_SUPPORTED:
            try:
                self.drop_target_register(DND_FILES)
                self.dnd_bind('<<DropEnter>>', self._on_enter)
                self.dnd_bind('<<DropLeave>>', self._on_leave)
                self.dnd_bind('<<Drop>>', self._on_drop)
                for child in [self.text_label, self.sub_label]:
                    child.drop_target_register(DND_FILES)
                    child.dnd_bind('<<DropEnter>>', self._on_enter)
                    child.dnd_bind('<<DropLeave>>', self._on_leave)
                    child.dnd_bind('<<Drop>>', self._on_drop)
            except Exception:
                pass

    def _on_enter(self, event):
        self.configure(border_color=COLORS["success"], border_width=3)
        self.text_label.configure(text="놓으면 추가됩니다!", text_color=COLORS["success"])

    def _on_leave(self, event):
        self.configure(border_color=COLORS["accent"], border_width=2)
        self.text_label.configure(
            text="여기에 파일을 드래그 앤 드롭 하세요",
            text_color=("gray40", "gray70")
        )

    def _on_drop(self, event):
        self._on_leave(event)
        if self.on_drop_callback:
            self.on_drop_callback(event)


# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# SidebarButton
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
class SidebarButton(ctk.CTkButton):
    def __init__(self, master, text, icon="", is_active=False, **kwargs):
        super().__init__(
            master,
            text=f"  {icon}  {text}",
            font=ctk.CTkFont(size=14),
            height=44, corner_radius=10, anchor="w",
            fg_color=COLORS["accent"] if is_active else "transparent",
            hover_color=COLORS["accent_hover"] if is_active else ("gray85", "gray25"),
            text_color="white" if is_active else ("gray20", "gray90"),
            **kwargs
        )

    def set_active(self, active):
        if active:
            self.configure(fg_color=COLORS["accent"], hover_color=COLORS["accent_hover"], text_color="white")
        else:
            self.configure(fg_color="transparent", hover_color=("gray85", "gray25"), text_color=("gray20", "gray90"))


# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
# Main App
# ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
class N2MDGui:
    def __init__(self, root):
        self.root = root
        self.root.title("n2md - Nothing to Markdown")

        try:
            self.root.update_idletasks()
            sw = self.root.winfo_screenwidth()
            sh = self.root.winfo_screenheight()
            w = max(int(sw * 0.5), 900)
            h = max(int(sh * 0.7), 650)
            x = (sw - w) // 2
            y = (sh - h) // 2
            self.root.geometry(f"{w}x{h}+{x}+{y}")
            self.root.minsize(850, 600)
        except Exception:
            self.root.geometry("1000x700")
            self.root.minsize(850, 600)

        self.root.resizable(True, True)
        self._converting = False
        self._current_page = "single"

        self.root.grid_columnconfigure(1, weight=1)
        self.root.grid_rowconfigure(0, weight=1)

        self._build_sidebar()
        self._build_content_area()
        self._build_single_page()
        self._build_folder_page()
        self._build_log_area()
        self._build_status_bar()
        self._show_page("single")

    # ─── Sidebar ──────────────────────────────────────────────
    def _build_sidebar(self):
        self.sidebar = ctk.CTkFrame(self.root, width=220, corner_radius=0)
        self.sidebar.grid(row=0, column=0, sticky="nsew")
        self.sidebar.grid_propagate(False)

        logo_frame = ctk.CTkFrame(self.sidebar, fg_color="transparent")
        logo_frame.pack(fill="x", padx=16, pady=(24, 8))
        ctk.CTkLabel(logo_frame, text="n2md", font=ctk.CTkFont(size=26, weight="bold"),
                     text_color=COLORS["accent"]).pack(anchor="w")
        ctk.CTkLabel(logo_frame, text="Nothing to Markdown", font=ctk.CTkFont(size=11),
                     text_color=("gray50", "gray55")).pack(anchor="w")

        ctk.CTkFrame(self.sidebar, height=1, fg_color=("gray80", "gray30")).pack(fill="x", padx=16, pady=(16, 16))
        ctk.CTkLabel(self.sidebar, text="변환 모드", font=ctk.CTkFont(size=11, weight="bold"),
                     text_color=("gray50", "gray55")).pack(anchor="w", padx=20, pady=(0, 8))

        self.nav_buttons = {}
        self.nav_buttons["single"] = SidebarButton(
            self.sidebar, text="단일 파일", icon="\U0001F4C4", is_active=True,
            command=lambda: self._show_page("single"))
        self.nav_buttons["single"].pack(fill="x", padx=12, pady=3)
        self.nav_buttons["folder"] = SidebarButton(
            self.sidebar, text="폴더 일괄", icon="\U0001F4C1",
            command=lambda: self._show_page("folder"))
        self.nav_buttons["folder"].pack(fill="x", padx=12, pady=3)

        ctk.CTkFrame(self.sidebar, fg_color="transparent").pack(fill="both", expand=True)
        ctk.CTkFrame(self.sidebar, height=1, fg_color=("gray80", "gray30")).pack(fill="x", padx=16, pady=(0, 12))

        self.theme_switch = ctk.CTkSwitch(
            self.sidebar, text="다크 모드", font=ctk.CTkFont(size=12),
            command=self._toggle_theme, onvalue=1, offvalue=0)
        self.theme_switch.pack(padx=20, pady=(0, 20), anchor="w")
        if ctk.get_appearance_mode() == "Dark":
            self.theme_switch.select()

    def _toggle_theme(self):
        ctk.set_appearance_mode("dark" if self.theme_switch.get() else "light")

    # ─── Content Area ─────────────────────────────────────────
    def _build_content_area(self):
        self.content = ctk.CTkFrame(self.root, fg_color="transparent")
        self.content.grid(row=0, column=1, sticky="nsew")
        self.content.grid_columnconfigure(0, weight=1)
        self.content.grid_rowconfigure(1, weight=3)
        self.content.grid_rowconfigure(2, weight=1)

    def _show_page(self, page_name):
        self._current_page = page_name
        for name, btn in self.nav_buttons.items():
            btn.set_active(name == page_name)
        if page_name == "single":
            self.single_page.grid(row=1, column=0, sticky="nsew", padx=20, pady=(10, 5))
            self.folder_page.grid_forget()
        else:
            self.folder_page.grid(row=1, column=0, sticky="nsew", padx=20, pady=(10, 5))
            self.single_page.grid_forget()

    # ─── Single File Page ─────────────────────────────────────
    def _build_single_page(self):
        self.single_page = ctk.CTkFrame(self.content, fg_color="transparent")

        # Header
        header = ctk.CTkFrame(self.single_page, fg_color="transparent")
        header.pack(fill="x", pady=(2, 4))
        ctk.CTkLabel(header, text="단일 파일 변환",
                     font=ctk.CTkFont(size=20, weight="bold")).pack(side="left")

        # File list (top)
        self.file_list = ItemListBox(
            self.single_page,
            placeholder="파일을 추가하거나 드래그 앤 드롭 하세요",
            icon="\U0001F4C4",
            is_folder_mode=False
        )
        self.file_list.pack(fill="both", expand=True, pady=(0, 4))

        # Rearrange file_list header: [파일 추가] ... [갯수] [목록 비우기]
        single_header = self.file_list.header
        self.file_list._count_label.pack_forget()
        self.file_list._count_label.pack(side="right", padx=(0, 8))

        ctk.CTkButton(single_header, text="파일 추가", width=80, height=26,
                      corner_radius=6, font=ctk.CTkFont(size=11),
                      fg_color=COLORS["accent"], hover_color=COLORS["accent_hover"],
                      command=self.browse_single_input).pack(side="left")

        # Output dir card (bottom)
        out_card = ctk.CTkFrame(self.single_page, corner_radius=12)
        out_card.pack(fill="x", pady=(0, 4))
        out_card.grid_columnconfigure(1, weight=1)

        ctk.CTkLabel(out_card, text="저장 폴더", font=ctk.CTkFont(size=13, weight="bold")).grid(
            row=0, column=0, padx=(20, 10), pady=8, sticky="w")
        self.single_output_var = ctk.StringVar()
        ctk.CTkEntry(out_card, textvariable=self.single_output_var,
                     placeholder_text="(선택) 비워두면 원본 파일 위치에 저장",
                     height=32, corner_radius=8).grid(row=0, column=1, padx=5, pady=8, sticky="ew")
        ctk.CTkButton(out_card, text="찾아보기", width=90, height=32, corner_radius=8,
                      fg_color=COLORS["accent"], hover_color=COLORS["accent_hover"],
                      command=self.browse_single_output).grid(row=0, column=2, padx=(5, 20), pady=8)

        # Convert button
        self.single_convert_btn = ctk.CTkButton(
            self.single_page, text="변환 시작", height=36,
            font=ctk.CTkFont(size=15, weight="bold"), corner_radius=10,
            fg_color=COLORS["accent"], hover_color=COLORS["accent_hover"],
            command=self.run_single_conversion)
        self.single_convert_btn.pack(fill="x", pady=(0, 5))

    # ─── Folder Page ──────────────────────────────────────────
    def _build_folder_page(self):
        self.folder_page = ctk.CTkScrollableFrame(self.content, fg_color="transparent")

        header = ctk.CTkFrame(self.folder_page, fg_color="transparent")
        header.pack(fill="x", pady=(2, 4))
        ctk.CTkLabel(header, text="폴더 일괄 변환",
                     font=ctk.CTkFont(size=20, weight="bold")).pack(side="left")

        self.include_subfolders_var = ctk.BooleanVar(value=False)

        # Folder list (top)
        self.folder_list = ItemListBox(
            self.folder_page,
            placeholder="폴더 또는 파일을 드래그 앤 드롭 하세요 (파일은 폴더로 자동 변환)",
            icon="\U0001F4C1",
            is_folder_mode=True,
            on_change=self._scan_folder_files
        )
        self.folder_list.pack(fill="x", pady=(0, 4))

        # Rearrange folder_list header: [폴더 추가] [하위 폴더] ... [갯수] [목록 비우기]
        folder_header = self.folder_list.header
        self.folder_list._count_label.pack_forget()
        self.folder_list._count_label.pack(side="right", padx=(0, 8))

        ctk.CTkButton(folder_header, text="폴더 추가", width=80, height=26,
                      corner_radius=6, font=ctk.CTkFont(size=11),
                      fg_color=COLORS["accent"], hover_color=COLORS["accent_hover"],
                      command=self.browse_folder_input).pack(side="left")
        ctk.CTkCheckBox(folder_header, text="하위 폴더",
                        variable=self.include_subfolders_var,
                        font=ctk.CTkFont(size=11),
                        checkbox_height=18, checkbox_width=18, corner_radius=4,
                        width=0).pack(side="left", padx=(10, 0))

        # Extension selection card
        ext_card = ctk.CTkFrame(self.folder_page, corner_radius=12)
        ext_card.pack(fill="x", pady=(0, 4))

        ext_header = ctk.CTkFrame(ext_card, fg_color="transparent")
        ext_header.pack(fill="x", padx=20, pady=(8, 4))
        ctk.CTkLabel(ext_header, text="변환할 확장자",
                     font=ctk.CTkFont(size=14, weight="bold")).pack(side="left")

        btn_frame = ctk.CTkFrame(ext_header, fg_color="transparent")
        btn_frame.pack(side="right")
        for text, cmd in [("전체 선택", self.select_all_exts),
                          ("전체 해제", self.deselect_all_exts),
                          ("선택 반전", self.invert_ext_selection)]:
            ctk.CTkButton(btn_frame, text=text, width=75, height=26, corner_radius=6,
                          font=ctk.CTkFont(size=11),
                          fg_color=("gray80", "gray30"), hover_color=("gray70", "gray40"),
                          text_color=("gray20", "gray90"), command=cmd).pack(side="left", padx=3)

        ext_grid = ctk.CTkFrame(ext_card, fg_color="transparent")
        ext_grid.pack(fill="x", padx=20, pady=(0, 8))
        self.ext_vars = {}
        self._ext_checkboxes = []
        self._ext_grid = ext_grid
        self._ext_item_width = 88  # checkbox width(76) + padx(12)
        for ext in SUPPORTED_EXTENSIONS:
            var = ctk.BooleanVar(value=True)
            self.ext_vars[ext] = var
            cb = ctk.CTkCheckBox(ext_grid, text=ext, variable=var, font=ctk.CTkFont(size=12),
                                 checkbox_height=18, checkbox_width=18, corner_radius=4,
                                 width=76)
            self._ext_checkboxes.append(cb)
        ext_grid.bind("<Configure>", self._reflow_ext_grid)

        # Output dir card (bottom)
        out_card = ctk.CTkFrame(self.folder_page, corner_radius=12)
        out_card.pack(fill="x", pady=(0, 4))
        out_card.grid_columnconfigure(1, weight=1)

        ctk.CTkLabel(out_card, text="저장 폴더", font=ctk.CTkFont(size=13, weight="bold")).grid(
            row=0, column=0, padx=(20, 10), pady=8, sticky="w")
        self.folder_output_var = ctk.StringVar()
        ctk.CTkEntry(out_card, textvariable=self.folder_output_var,
                     placeholder_text="(선택) 비워두면 입력 폴더에 저장",
                     height=32, corner_radius=8).grid(row=0, column=1, padx=5, pady=8, sticky="ew")
        ctk.CTkButton(out_card, text="찾아보기", width=90, height=32, corner_radius=8,
                      fg_color=COLORS["accent"], hover_color=COLORS["accent_hover"],
                      command=self.browse_folder_output).grid(row=0, column=2, padx=(5, 20), pady=8)

        # Convert button
        self.folder_convert_btn = ctk.CTkButton(
            self.folder_page, text="일괄 변환 시작", height=36,
            font=ctk.CTkFont(size=15, weight="bold"), corner_radius=10,
            fg_color=COLORS["accent"], hover_color=COLORS["accent_hover"],
            command=self.run_folder_conversion)
        self.folder_convert_btn.pack(fill="x", pady=(0, 5))

    # ─── Log Area ─────────────────────────────────────────────
    def _build_log_area(self):
        log_container = ctk.CTkFrame(self.content, corner_radius=12)
        log_container.grid(row=2, column=0, sticky="nsew", padx=20, pady=(2, 6))
        log_container.grid_columnconfigure(0, weight=1)
        log_container.grid_rowconfigure(1, weight=1)

        log_header = ctk.CTkFrame(log_container, fg_color="transparent")
        log_header.grid(row=0, column=0, sticky="ew", padx=16, pady=(6, 2))
        ctk.CTkLabel(log_header, text="진행 상황",
                     font=ctk.CTkFont(size=13, weight="bold")).pack(side="left")
        ctk.CTkButton(log_header, text="로그 지우기", width=70, height=26, corner_radius=6,
                      font=ctk.CTkFont(size=11),
                      fg_color=("gray80", "gray30"), hover_color=("gray70", "gray40"),
                      text_color=("gray20", "gray90"), command=self._clear_log).pack(side="right")

        self.progress_bar = ctk.CTkProgressBar(log_container, height=6, corner_radius=3,
                                                progress_color=COLORS["accent"])
        self.progress_bar.grid(row=0, column=0, sticky="ew", padx=16, pady=(30, 0))
        self.progress_bar.set(0)

        self.log_text = ctk.CTkTextbox(
            log_container, height=70, corner_radius=0,
            font=ctk.CTkFont(family="Consolas" if platform.system() == "Windows" else "monospace", size=12),
            state="disabled", border_width=0, fg_color="transparent")
        self.log_text.grid(row=1, column=0, sticky="nsew", padx=12, pady=(2, 6))

    # ─── Status Bar ───────────────────────────────────────────
    def _build_status_bar(self):
        self.status_bar = ctk.CTkFrame(self.root, height=28, corner_radius=0)
        self.status_bar.grid(row=1, column=0, columnspan=2, sticky="ew")

        self.status_label = ctk.CTkLabel(self.status_bar, text="준비됨",
                                          font=ctk.CTkFont(size=11),
                                          text_color=("gray50", "gray55"))
        self.status_label.pack(side="left", padx=16, pady=4)

        dnd_text = "드래그 앤 드롭 지원" if DND_SUPPORTED else "드래그 앤 드롭 미지원"
        dnd_color = COLORS["success"] if DND_SUPPORTED else COLORS["warning"]
        ctk.CTkLabel(self.status_bar, text=dnd_text, font=ctk.CTkFont(size=11),
                     text_color=dnd_color).pack(side="right", padx=16, pady=4)

    # ─── Helpers ──────────────────────────────────────────────
    def log(self, message):
        self.log_text.configure(state="normal")
        self.log_text.insert("end", message + "\n")
        self.log_text.see("end")
        self.log_text.configure(state="disabled")
        self.root.update_idletasks()

    def _clear_log(self):
        self.log_text.configure(state="normal")
        self.log_text.delete("1.0", "end")
        self.log_text.configure(state="disabled")
        self.progress_bar.set(0)
        self.status_label.configure(text="준비됨")

    def _set_status(self, text, color=None):
        self.status_label.configure(text=text)
        self.status_label.configure(text_color=color or ("gray50", "gray55"))

    def _set_converting(self, converting):
        self._converting = converting
        state = "disabled" if converting else "normal"
        self.single_convert_btn.configure(state=state)
        self.folder_convert_btn.configure(state=state)
        if converting:
            self.progress_bar.configure(mode="indeterminate")
            self.progress_bar.start()
        else:
            self.progress_bar.stop()
            self.progress_bar.configure(mode="determinate")

    # ─── Browse Dialogs ───────────────────────────────────────
    def browse_single_input(self):
        filetypes = [
            ("지원하는 모든 파일", " ".join(f"*{ext}" for ext in SUPPORTED_EXTENSIONS)),
            ("모든 파일", "*.*")
        ]
        filepaths = filedialog.askopenfilenames(title="변환할 문서 파일 선택", filetypes=filetypes)
        if filepaths:
            self.file_list.add_paths(list(filepaths))

    def browse_single_output(self):
        folderpath = filedialog.askdirectory(title="마크다운을 저장할 폴더 선택")
        if folderpath:
            self.single_output_var.set(folderpath)

    def browse_folder_input(self):
        folderpath = filedialog.askdirectory(title="변환할 문서들이 있는 폴더 선택")
        if folderpath:
            self.folder_list.add_paths([folderpath])

    def browse_folder_output(self):
        folderpath = filedialog.askdirectory(title="마크다운을 저장할 폴더 선택")
        if folderpath:
            self.folder_output_var.set(folderpath)

    # ─── Extension Grid Reflow ────────────────────────────────
    def _reflow_ext_grid(self, event=None):
        width = self._ext_grid.winfo_width()
        if width <= 1:
            return
        cols = max(1, width // self._ext_item_width)
        for i, cb in enumerate(self._ext_checkboxes):
            r, c = divmod(i, cols)
            cb.grid(row=r, column=c, padx=6, pady=3, sticky="w")

    # ─── Extension Selection ──────────────────────────────────
    def select_all_exts(self):
        for var in self.ext_vars.values():
            var.set(True)

    def deselect_all_exts(self):
        for var in self.ext_vars.values():
            var.set(False)

    def invert_ext_selection(self):
        for var in self.ext_vars.values():
            var.set(not var.get())

    # ─── Folder file count scan ───────────────────────────────
    def _scan_folder_files(self):
        selected_exts = [ext for ext, var in self.ext_vars.items() if var.get()]
        for item in self.folder_list.get_all_items():
            if item["status"] != "pending":
                continue
            folder = Path(item["path"])
            if not folder.exists() or not folder.is_dir():
                continue
            count = 0
            if self.include_subfolders_var.get():
                for ext in selected_exts:
                    count += len(list(folder.rglob(f"*{ext}")))
            else:
                for f in folder.iterdir():
                    if f.is_file() and f.suffix.lower() in selected_exts:
                        count += 1
            self.folder_list.set_folder_file_count(item["path"], count)

    # ─── Conversion Logic ─────────────────────────────────────
    def _convert_file(self, input_path: Path, output_dir: Path, base_input_dir: Optional[Path] = None):
        """Returns (success: bool, output_filename: str or None, error: str or None)"""
        ext = input_path.suffix.lower()
        converter = get_converter(ext)
        if not converter:
            return False, None, f"지원하지 않는 확장자: {ext}"

        try:
            markdown_output = converter.convert(input_path)

            target_dir = output_dir
            if base_input_dir and self.include_subfolders_var.get():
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

    def run_single_conversion(self):
        if self._converting:
            return

        pending = self.file_list.get_pending_items()
        if not pending:
            if self.file_list.get_all_items():
                messagebox.showinfo("알림", "모든 파일이 이미 변환되었습니다.\n목록을 비우고 새 파일을 추가하세요.")
            else:
                messagebox.showwarning("입력 필요", "변환할 파일을 추가해주세요.")
            return

        output_dir_str = self.single_output_var.get()

        def task():
            self._set_converting(True)
            self._set_status("변환 중...", COLORS["accent"])
            self.log(f"\n{'─' * 40}")
            self.log(f"파일 변환 시작 (총 {len(pending)}개)")
            self.log(f"{'─' * 40}")

            success_count = 0
            for i, item in enumerate(pending):
                input_path = Path(item["path"])
                if not input_path.exists():
                    self.file_list.mark_error(item["path"], "파일 없음")
                    self.log(f"  [건너뜀] 파일 없음: {input_path.name}")
                    continue

                output_dir = Path(output_dir_str) if output_dir_str else input_path.parent
                self.log(f"  변환 중: {input_path.name}")

                ok, out_name, err = self._convert_file(input_path, output_dir)
                if ok:
                    self.file_list.mark_done(item["path"], out_name)
                    self.log(f"  \u2713 {out_name}")
                    success_count += 1
                else:
                    self.file_list.mark_error(item["path"], err or "알 수 없는 오류")
                    self.log(f"  \u2717 {input_path.name}: {err}")

                self.progress_bar.set((i + 1) / len(pending))

            self.log(f"\n완료! (성공: {success_count}/{len(pending)})")
            color = COLORS["success"] if success_count == len(pending) else COLORS["warning"]
            self._set_status(f"변환 완료 - 성공: {success_count}/{len(pending)}", color)
            self._set_converting(False)

        threading.Thread(target=task, daemon=True).start()

    def run_folder_conversion(self):
        if self._converting:
            return

        pending = self.folder_list.get_pending_items()
        if not pending:
            if self.folder_list.get_all_items():
                messagebox.showinfo("알림", "모든 폴더가 이미 변환되었습니다.\n목록을 비우고 새 폴더를 추가하세요.")
            else:
                messagebox.showwarning("입력 필요", "변환할 폴더를 추가해주세요.")
            return

        selected_exts = [ext for ext, var in self.ext_vars.items() if var.get()]
        if not selected_exts:
            messagebox.showwarning("선택 필요", "변환할 확장자를 하나 이상 선택해주세요.")
            return

        output_folder_str = self.folder_output_var.get()

        def task():
            self._set_converting(True)
            self._set_status("일괄 변환 중...", COLORS["accent"])
            self.log(f"\n{'─' * 40}")
            self.log(f"폴더 일괄 변환 시작 (총 {len(pending)}개 폴더)")
            self.log(f"{'─' * 40}")

            total_success = 0
            total_files = 0

            for folder_item in pending:
                input_dir = Path(folder_item["path"])
                if not input_dir.exists() or not input_dir.is_dir():
                    self.folder_list.mark_error(folder_item["path"], "폴더 없음")
                    continue

                self.log(f"\n[폴더] {truncate_path(str(input_dir))}")
                output_dir = Path(output_folder_str) if output_folder_str else input_dir

                files = []
                if self.include_subfolders_var.get():
                    for ext in selected_exts:
                        for f in input_dir.rglob(f"*{ext}"):
                            if f.is_file():
                                files.append(f)
                else:
                    for f in input_dir.iterdir():
                        if f.is_file() and f.suffix.lower() in selected_exts:
                            files.append(f)

                if not files:
                    self.folder_list.mark_folder_done(folder_item["path"], 0, 0)
                    self.log("  파일 없음")
                    continue

                total_files += len(files)
                self.log(f"  {len(files)}개 파일 발견")

                success = 0
                for i, f in enumerate(files):
                    self.log(f"  변환 중: {f.name}")
                    ok, out_name, err = self._convert_file(f, output_dir, base_input_dir=input_dir)
                    if ok:
                        self.log(f"    \u2713 {out_name}")
                        success += 1
                        total_success += 1
                    else:
                        self.log(f"    \u2717 {f.name}: {err}")
                    self.progress_bar.set((i + 1) / len(files))

                self.folder_list.mark_folder_done(folder_item["path"], success, len(files))

            self.log(f"\n전체 완료! (총 성공: {total_success}/{total_files})")
            color = COLORS["success"] if total_success == total_files else COLORS["warning"]
            self._set_status(f"일괄 변환 완료 - 성공: {total_success}/{total_files}", color)
            self._set_converting(False)

        threading.Thread(target=task, daemon=True).start()


if __name__ == "__main__":
    initial_theme = get_system_theme()
    ctk.set_appearance_mode(initial_theme)
    ctk.set_default_color_theme("blue")

    if DND_SUPPORTED:
        root = CTkDnDRoot()
    else:
        root = ctk.CTk()

    app = N2MDGui(root)
    root.mainloop()
