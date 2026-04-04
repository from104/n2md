from pathlib import Path
import ebooklib
from ebooklib import epub
from bs4 import BeautifulSoup
import markdownify
from .base import BaseConverter

class EbookConverter(BaseConverter):
    def convert(self, file_path: Path) -> str:
        try:
            book = epub.read_epub(str(file_path))
            content = []
            
            # Iterate through items
            for item in book.get_items():
                if item.get_type() == ebooklib.ITEM_DOCUMENT:
                    # Get HTML content
                    html_content = item.get_content().decode('utf-8', errors='ignore')
                    # Parse with BS4 to get clean structure if needed, or just pass to markdownify
                    soup = BeautifulSoup(html_content, 'html.parser')
                    # Convert to markdown
                    md = markdownify.markdownify(str(soup), heading_style="ATX")
                    content.append(md)
            
            return "\n\n".join(content)
        except Exception as e:
            return f"Error converting EPUB: {str(e)}"
