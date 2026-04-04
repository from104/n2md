import os
from pathlib import Path
from PIL import Image
import pytesseract
from .base import BaseConverter
import platform


if platform.system() == "Windows":
    _candidates = [
        Path(r"C:\Program Files\Tesseract-OCR\tesseract.exe"),
        Path(r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe"),
    ]
    for _p in _candidates:
        if _p.exists():
            pytesseract.pytesseract.tesseract_cmd = str(_p)
            break

# Also check user tessdata directory (for CJK language packs)
_user_tessdata = Path(os.path.expanduser("~")) / "tessdata"
if _user_tessdata.exists() and any(_user_tessdata.glob("*.traineddata")):
    os.environ.setdefault("TESSDATA_PREFIX", str(_user_tessdata))


def _get_available_langs():
    """Detect installed Tesseract languages and return a lang string."""
    try:
        langs = pytesseract.get_languages(config="")
        langs = [l for l in langs if l != "osd"]
        if langs:
            return "+".join(langs)
    except Exception:
        pass
    return "eng"


class ImageConverter(BaseConverter):
    def convert(self, file_path: Path) -> str:
        try:
            if not file_path.exists():
                return f"Error: Image file not found: {file_path.name}"

            try:
                pytesseract.get_tesseract_version()
            except pytesseract.TesseractNotFoundError:
                return (
                    "> **Warning**: Tesseract OCR is not found or not installed.\n"
                    "> Please install tesseract-ocr to enable image-to-text conversion.\n"
                    "> \n"
                    "> On Ubuntu: `sudo apt-get install tesseract-ocr tesseract-ocr-kor`\n"
                    "> On macOS: `brew install tesseract tesseract-lang`\n"
                    "> On Windows: Install from https://github.com/UB-Mannheim/tesseract/wiki\n"
                    f"\nImage file: `{file_path.name}`"
                )
            except Exception:
                pass

            lang = _get_available_langs()
            image = Image.open(file_path)
            text = pytesseract.image_to_string(image, lang=lang)

            if not text.strip():
                return f"_No text detected in image: {file_path.name}_"

            return text

        except ImportError:
            return "Error: pytesseract or Pillow not installed properly."
        except Exception as e:
            return f"Error converting Image: {str(e)}"
