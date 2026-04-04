from pathlib import Path
from striprtf.striprtf import rtf_to_text
from .base import BaseConverter

class RtfConverter(BaseConverter):
    def convert(self, file_path: Path) -> str:
        try:
            with open(file_path, 'r', encoding='utf-8', errors='ignore') as f:
                rtf_content = f.read()
            
            return rtf_to_text(rtf_content)
        except Exception as e:
            return f"Error converting RTF: {str(e)}"
