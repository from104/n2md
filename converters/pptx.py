from pathlib import Path
from pptx import Presentation
from .base import BaseConverter

class PptxConverter(BaseConverter):
    def convert(self, file_path: Path) -> str:
        """Convert PPTX to Markdown using python-pptx."""
        prs = Presentation(file_path)
        markdown_output = []

        for i, slide in enumerate(prs.slides):
            markdown_output.append(f"## Slide {i + 1}")
            
            # Extract title if available
            if slide.shapes.title:
                markdown_output.append(f"### {slide.shapes.title.text}")

            for shape in slide.shapes:
                if not shape.has_text_frame:
                    continue
                
                # Skip title as we already handled it
                if shape == slide.shapes.title:
                    continue
                
                for paragraph in shape.text_frame.paragraphs:
                    text = paragraph.text.strip()
                    if text:
                        # Basic bullet point detection (naive)
                        if paragraph.level > 0:
                            indent = "  " * paragraph.level
                            markdown_output.append(f"{indent}- {text}")
                        else:
                            markdown_output.append(text)
            
            markdown_output.append("\n---\n") # Slide separator

        return "\n".join(markdown_output)
