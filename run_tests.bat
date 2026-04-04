@echo off
REM Test runner script for n2md on Windows

echo.
echo ========================================
echo   n2md Test Runner (Windows)
echo ========================================
echo.

REM Check if venv exists
if not exist "venv\Scripts\activate.bat" (
    echo [ERROR] Virtual environment not found!
    echo Please run: python -m venv venv
    echo Then run: venv\Scripts\activate
    echo Then run: pip install -r requirements.txt
    pause
    exit /b 1
)

REM Activate virtual environment
call venv\Scripts\activate.bat

REM Check if pytest is installed
python -m pytest --version >nul 2>&1
if %errorlevel% neq 0 (
    echo [INFO] pytest not found. Installing...
    pip install pytest pytest-cov
)

REM Run tests
echo.
echo [INFO] Running tests...
echo.
python -m pytest tests/ -v --tb=short %*

REM Capture exit code
set EXIT_CODE=%errorlevel%

echo.
if %EXIT_CODE% equ 0 (
    echo [SUCCESS] All tests passed!
) else (
    echo [FAILED] Some tests failed. Exit code: %EXIT_CODE%
)
echo.

pause

exit /b %EXIT_CODE%
