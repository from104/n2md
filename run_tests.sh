#!/bin/bash

# Test runner script for n2md on Linux/macOS

cd "$(dirname "$0")"

echo ""
echo "========================================"
echo "  n2md Test Runner (Linux/macOS)"
echo "========================================"
echo ""

# Check if venv exists
if [ ! -f "venv/bin/activate" ]; then
    echo "[ERROR] Virtual environment not found!"
    echo "Please run: python3 -m venv venv"
    echo "Then run: source venv/bin/activate"
    echo "Then run: pip install -r requirements.txt"
    exit 1
fi

# Activate virtual environment
source venv/bin/activate

# Check if pytest is installed
if ! python -m pytest --version > /dev/null 2>&1; then
    echo "[INFO] pytest not found. Installing..."
    pip install pytest pytest-cov
fi

# Run tests
echo ""
echo "[INFO] Running tests..."
echo ""
python -m pytest tests/ -v --tb=short "$@"

EXIT_CODE=$?

echo ""
if [ $EXIT_CODE -eq 0 ]; then
    echo "[SUCCESS] All tests passed!"
else
    echo "[FAILED] Some tests failed. Exit code: $EXIT_CODE"
fi
echo ""

exit $EXIT_CODE
