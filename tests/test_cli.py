"""Tests for CLI functionality in main.py."""

import os
import pytest
from pathlib import Path
from typer.testing import CliRunner

from main import app, get_converter, is_url

runner = CliRunner()


class TestGetConverter:
    """Tests for get_converter function."""

    def test_pdf_converter(self):
        converter = get_converter(".pdf")
        assert converter is not None
        assert converter.__class__.__name__ == "PDFConverter"

    def test_docx_converter(self):
        converter = get_converter(".docx")
        assert converter is not None
        assert converter.__class__.__name__ == "DocxConverter"

    def test_hwp_converter(self):
        converter = get_converter(".hwp")
        assert converter is not None
        assert converter.__class__.__name__ == "HwpConverter"

    def test_hwpx_converter(self):
        converter = get_converter(".hwpx")
        assert converter is not None
        assert converter.__class__.__name__ == "HwpxConverter"

    def test_pptx_converter(self):
        converter = get_converter(".pptx")
        assert converter is not None
        assert converter.__class__.__name__ == "PptxConverter"

    def test_excel_xlsx(self):
        converter = get_converter(".xlsx")
        assert converter is not None
        assert converter.__class__.__name__ == "ExcelConverter"

    def test_excel_xls(self):
        converter = get_converter(".xls")
        assert converter is not None
        assert converter.__class__.__name__ == "ExcelConverter"

    def test_excel_csv(self):
        converter = get_converter(".csv")
        assert converter is not None
        assert converter.__class__.__name__ == "ExcelConverter"

    def test_epub_converter(self):
        converter = get_converter(".epub")
        assert converter is not None
        assert converter.__class__.__name__ == "EbookConverter"

    def test_odt_converter(self):
        converter = get_converter(".odt")
        assert converter is not None
        assert converter.__class__.__name__ == "OdfConverter"

    def test_rtf_converter(self):
        converter = get_converter(".rtf")
        assert converter is not None
        assert converter.__class__.__name__ == "RtfConverter"

    def test_image_png(self):
        converter = get_converter(".png")
        assert converter is not None
        assert converter.__class__.__name__ == "ImageConverter"

    def test_image_jpg(self):
        converter = get_converter(".jpg")
        assert converter is not None
        assert converter.__class__.__name__ == "ImageConverter"

    def test_image_jpeg(self):
        converter = get_converter(".jpeg")
        assert converter is not None
        assert converter.__class__.__name__ == "ImageConverter"

    def test_unsupported_extension(self):
        assert get_converter(".xyz") is None

    def test_unsupported_txt(self):
        """txt is no longer supported."""
        assert get_converter(".txt") is None

    def test_case_insensitive(self):
        converter = get_converter(".PDF")
        assert converter is not None
        assert converter.__class__.__name__ == "PDFConverter"


class TestIsUrl:
    """Tests for is_url function."""

    def test_http_url(self):
        assert is_url("http://example.com") is True

    def test_https_url(self):
        assert is_url("https://example.com") is True

    def test_file_path(self):
        assert is_url("/path/to/file.pdf") is False

    def test_relative_path(self):
        assert is_url("./file.pdf") is False

    def test_windows_path(self):
        assert is_url("C:\\Users\\file.pdf") is False


class TestConvertCommand:
    """Tests for the convert command."""

    def test_convert_nonexistent_file(self, tmp_path):
        nonexistent_file = tmp_path / "nonexistent.pdf"
        result = runner.invoke(app, [str(nonexistent_file)])
        assert result.exit_code == 1
        assert "not found" in result.stdout.lower()

    def test_convert_unsupported_extension(self, tmp_path):
        input_file = tmp_path / "test.xyz"
        input_file.write_text("content", encoding="utf-8")
        result = runner.invoke(app, [str(input_file)])
        assert result.exit_code == 1
        assert "unsupported" in result.stdout.lower()

    def test_convert_csv_file(self, tmp_path):
        """Test converting a CSV file (lightweight, no external deps)."""
        input_file = tmp_path / "test.csv"
        input_file.write_text("Name,Age\nAlice,30\nBob,25", encoding="utf-8")
        output_file = tmp_path / "test.md"
        result = runner.invoke(app, [str(input_file), "--output", str(output_file)])
        assert result.exit_code == 0
        assert output_file.exists()
        content = output_file.read_text(encoding="utf-8")
        assert "Alice" in content
        assert "|" in content

    def test_convert_with_llm_polish_no_key(self, tmp_path, monkeypatch):
        """Test LLM polishing without API key (should skip polish)."""
        monkeypatch.delenv("GEMINI_API_KEY", raising=False)
        input_file = tmp_path / "test.csv"
        input_file.write_text("Name,Age\nAlice,30", encoding="utf-8")
        output_file = tmp_path / "test.md"
        result = runner.invoke(app, [str(input_file), "--output", str(output_file), "--model", "gemini-1.5-flash"])
        assert result.exit_code == 0
        assert output_file.exists()
