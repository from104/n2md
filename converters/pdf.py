import re
from pathlib import Path
import pymupdf
import pymupdf4llm
from .base import BaseConverter


def _ocr_page(page, lang: str) -> str:
    """Render a PDF page to image and run Tesseract OCR."""
    from PIL import Image
    import pytesseract
    import io

    pix = page.get_pixmap(dpi=300)
    img = Image.open(io.BytesIO(pix.tobytes("png")))
    text = pytesseract.image_to_string(img, lang=lang)
    return text.strip()


def _is_text_sparse(md_text: str, page_count: int) -> bool:
    """Check if extracted markdown has too little real text content."""
    clean = re.sub(r'!\[.*?\]\(.*?\)', '', md_text)  # remove image refs
    clean = re.sub(r'[#\-\*_\s\n]', '', clean)       # remove markdown syntax/whitespace
    avg_chars = len(clean) / max(page_count, 1)
    return avg_chars < 20


class PDFConverter(BaseConverter):
    def convert(self, file_path: Path) -> str:
        """Convert PDF to Markdown. Falls back to OCR for image-based/scanned PDFs."""
        img_dir = file_path.parent / f"{file_path.stem}_images"

        md_text = pymupdf4llm.to_markdown(
            str(file_path),
            write_images=True,
            image_path=str(img_dir),
            image_format="png"
        )

        doc = pymupdf.open(str(file_path))
        page_count = len(doc)

        if not _is_text_sparse(md_text, page_count):
            doc.close()
            return md_text

        # Fallback: OCR for scanned/image-based PDFs
        try:
            from .image import _get_available_langs
            lang = _get_available_langs()
        except Exception:
            lang = "eng"

        ocr_parts = []
        for i, page in enumerate(doc):
            try:
                page_text = _ocr_page(page, lang)
                if page_text:
                    ocr_parts.append(f"## Page {i + 1}\n\n{page_text}")
                else:
                    ocr_parts.append(f"## Page {i + 1}\n\n_No text detected._")
            except Exception as e:
                ocr_parts.append(f"## Page {i + 1}\n\n_OCR failed: {e}_")

        doc.close()
        return "\n\n".join(ocr_parts)
