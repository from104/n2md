#!/bin/bash
cd "$(dirname "$0")"

# Find python command (python3 preferred, fallback to python)
if command -v python3 &>/dev/null; then
    PYTHON=python3
elif command -v python &>/dev/null; then
    PYTHON=python
else
    echo "[Error] Python not found. Please install Python 3.9+."
    exit 1
fi

if [ ! -d "venv" ]; then
    echo "[System] Creating virtual environment..."
    $PYTHON -m venv venv
fi

source venv/bin/activate

echo "[System] Checking dependencies..."
pip install -r requirements.txt

echo "[System] Launching n2md GUI..."
python gui_qt.py
