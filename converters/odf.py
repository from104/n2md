from pathlib import Path
from odf import text, teletype
from odf.opendocument import load
from .base import BaseConverter

class OdfConverter(BaseConverter):
    def convert(self, file_path: Path) -> str:
        try:
            doc = load(str(file_path))
            content = []
            
            # Extract text from paragraphs
            for element in doc.getElementsByType(text.P):
                content.append(teletype.extractText(element))
                
            # Extract text from headers
            for element in doc.getElementsByType(text.H):
                # Simple header formatting based on level if available, defaulting to h1
                level = element.getAttribute('outlinelevel')
                prefix = "#" * int(level) + " " if level else "## "
                content.append(prefix + teletype.extractText(element))

            return "\n\n".join(content)
        except Exception as e:
            return f"Error converting ODF: {str(e)}"
