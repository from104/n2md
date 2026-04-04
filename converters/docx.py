from pathlib import Path
import mammoth
from markdownify import markdownify as md
from .base import BaseConverter

class DocxConverter(BaseConverter):
    def convert(self, file_path: Path) -> str:
        """Convert DOCX to Markdown using mammoth and markdownify."""
        with open(file_path, "rb") as docx_file:
            result = mammoth.convert_to_html(docx_file)
            html = result.value
            messages = result.messages # Warnings
            # In a real app, we might log these messages.
            
        return md(html)
