import requests
from pathlib import Path
from bs4 import BeautifulSoup
from markdownify import markdownify
from .base import BaseConverter


class WebConverter(BaseConverter):
    def convert(self, source) -> str:
        """
        Convert a URL or local HTML file to Markdown.
        Accepts a URL string or a Path to a local .html/.htm file.
        """
        if isinstance(source, str) and (source.startswith("http://") or source.startswith("https://")):
            response = requests.get(source, timeout=30)
            response.raise_for_status()
            html = response.text
        else:
            file_path = Path(source) if not isinstance(source, Path) else source
            if not file_path.exists():
                raise FileNotFoundError(f"File not found: {file_path}")
            html = file_path.read_text(encoding="utf-8")

        soup = BeautifulSoup(html, "html.parser")

        # Remove script and style elements
        for tag in soup(["script", "style", "nav", "footer", "header"]):
            tag.decompose()

        # Extract main content if available
        main = soup.find("main") or soup.find("article") or soup.find("body") or soup
        return markdownify(str(main), heading_style="ATX", strip=["img"])
