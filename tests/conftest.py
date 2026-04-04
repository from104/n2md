"""Pytest configuration and shared fixtures for n2md tests."""

import pytest
from pathlib import Path
import tempfile


@pytest.fixture
def sample_csv_content():
    """Provide sample CSV content."""
    return """Name,Age,City,Occupation
Alice,30,Seoul,Engineer
Bob,25,Busan,Designer
Charlie,35,Incheon,Manager
"""


@pytest.fixture
def temp_dir(tmp_path):
    """Alias for tmp_path for backward compatibility."""
    return tmp_path


@pytest.fixture(scope="session")
def output_dir():
    """Provide a temporary output directory for the entire test session."""
    with tempfile.TemporaryDirectory() as tmpdir:
        yield Path(tmpdir)
