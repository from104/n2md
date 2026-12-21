#!/usr/bin/env python3
"""Cross-platform launcher for n2md (Windows & Linux)."""

import subprocess
import sys
import os
from pathlib import Path

PROJECT_DIR = Path(__file__).parent.resolve()
VENV_DIR = PROJECT_DIR / "venv"


def get_venv_python() -> Path:
    """Return the venv python executable path for the current OS."""
    if sys.platform == "win32":
        return VENV_DIR / "Scripts" / "python.exe"
    return VENV_DIR / "bin" / "python"


def get_venv_pip() -> Path:
    if sys.platform == "win32":
        return VENV_DIR / "Scripts" / "pip.exe"
    return VENV_DIR / "bin" / "pip"


def ensure_venv():
    """Create venv if it doesn't exist."""
    if not VENV_DIR.exists():
        print("[n2md] Creating virtual environment...")
        subprocess.check_call([sys.executable, "-m", "venv", str(VENV_DIR)])

    pip = get_venv_pip()
    if not pip.exists():
        print("[n2md] ERROR: venv pip not found after creation.")
        sys.exit(1)

    print("[n2md] Installing/updating dependencies...")
    subprocess.check_call(
        [str(pip), "install", "-q", "-r", str(PROJECT_DIR / "requirements.txt")]
    )


def run_gui():
    ensure_venv()
    py = get_venv_python()
    print("[n2md] Launching GUI...")
    subprocess.call([str(py), str(PROJECT_DIR / "gui_qt.py")])


def run_cli(extra_args):
    ensure_venv()
    py = get_venv_python()
    subprocess.call([str(py), str(PROJECT_DIR / "main.py")] + extra_args)


def run_tests(extra_args):
    ensure_venv()
    py = get_venv_python()
    print("[n2md] Running tests...")
    code = subprocess.call(
        [str(py), "-m", "pytest", str(PROJECT_DIR / "tests"), "-v", "--tb=short"]
        + extra_args
    )
    sys.exit(code)


def main():
    if len(sys.argv) < 2:
        print("Usage: python run.py <command> [args...]")
        print("")
        print("Commands:")
        print("  gui      Launch the GUI")
        print("  convert  Run CLI converter (pass file args after)")
        print("  test     Run test suite")
        sys.exit(0)

    command = sys.argv[1]
    extra = sys.argv[2:]

    if command == "gui":
        run_gui()
    elif command == "convert":
        run_cli(["convert"] + extra)
    elif command == "test":
        run_tests(extra)
    else:
        print(f"[n2md] Unknown command: {command}")
        print("Available: gui, convert, test")
        sys.exit(1)


if __name__ == "__main__":
    main()
