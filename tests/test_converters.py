"""Tests for individual converters."""

import pytest
from pathlib import Path
from converters import (
    DocxConverter,
    PDFConverter,
    ExcelConverter,
    ImageConverter,
)


class TestExcelConverter:
    """Tests for ExcelConverter."""

    def test_convert_csv(self, tmp_path):
        test_file = tmp_path / "test.csv"
        test_file.write_text("Name,Age,City\nAlice,30,Seoul\nBob,25,Busan", encoding="utf-8")
        converter = ExcelConverter()
        result = converter.convert(test_file)
        assert "Name" in result
        assert "Alice" in result
        assert "|" in result

    def test_convert_xlsx(self, tmp_path):
        import pandas as pd
        test_file = tmp_path / "test.xlsx"
        df = pd.DataFrame({
            "Product": ["Apple", "Banana", "Orange"],
            "Price": [1000, 800, 1200],
            "Stock": [50, 30, 40]
        })
        df.to_excel(test_file, index=False)
        converter = ExcelConverter()
        result = converter.convert(test_file)
        assert "Product" in result
        assert "Apple" in result
        assert "|" in result

    def test_convert_empty_csv(self, tmp_path):
        test_file = tmp_path / "empty.csv"
        test_file.write_text("", encoding="utf-8")
        converter = ExcelConverter()
        result = converter.convert(test_file)
        assert isinstance(result, str)


class TestImageConverter:
    """Tests for ImageConverter."""

    def test_convert_image(self, tmp_path):
        from PIL import Image
        test_file = tmp_path / "test.png"
        img = Image.new('RGB', (100, 100), color='red')
        img.save(test_file)
        converter = ImageConverter()
        result = converter.convert(test_file)
        assert isinstance(result, str)

    def test_convert_nonexistent_image(self, tmp_path):
        test_file = tmp_path / "nonexistent.png"
        converter = ImageConverter()
        result = converter.convert(test_file)
        assert "Error" in result or "error" in result


class TestDocxConverter:
    """Tests for DocxConverter."""

    def test_convert_simple_docx(self, tmp_path):
        from docx import Document
        test_file = tmp_path / "test.docx"
        doc = Document()
        doc.add_heading("Test Document", 0)
        doc.add_paragraph("This is a test paragraph.")
        doc.save(test_file)
        converter = DocxConverter()
        result = converter.convert(test_file)
        assert "Test Document" in result
        assert "test paragraph" in result.lower()

    def test_convert_docx_with_lists(self, tmp_path):
        from docx import Document
        test_file = tmp_path / "test_list.docx"
        doc = Document()
        doc.add_heading("Shopping List", 0)
        doc.add_paragraph("Apples", style='List Bullet')
        doc.add_paragraph("Bananas", style='List Bullet')
        doc.save(test_file)
        converter = DocxConverter()
        result = converter.convert(test_file)
        assert "Shopping List" in result
        assert "Apples" in result


class TestPDFConverter:
    """Tests for PDFConverter."""

    def test_convert_simple_pdf(self, tmp_path):
        from reportlab.pdfgen import canvas
        from reportlab.lib.pagesizes import letter
        test_file = tmp_path / "test.pdf"
        c = canvas.Canvas(str(test_file), pagesize=letter)
        c.drawString(100, 750, "Hello, PDF!")
        c.save()
        converter = PDFConverter()
        result = converter.convert(test_file)
        assert isinstance(result, str)


class TestBaseConverter:
    """Tests for BaseConverter abstract class."""

    def test_base_converter_is_abstract(self):
        from converters.base import BaseConverter
        with pytest.raises(TypeError):
            BaseConverter()
