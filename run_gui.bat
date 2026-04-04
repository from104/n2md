@echo off
setlocal
cd /d "%~dp0"

if not exist venv (
    echo [System] Creating virtual environment...
    python -m venv venv
)

call venv\Scripts\activate

echo [System] Checking dependencies...
pip install -r requirements.txt

echo [System] Launching n2md GUI...
python gui_qt.py

pause
