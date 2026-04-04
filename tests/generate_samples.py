import os
from pathlib import Path
from docx import Document
from pptx import Presentation
import pandas as pd
from reportlab.pdfgen import canvas
import zipfile
import lxml.etree as ET
from ebooklib import epub
from odf.opendocument import OpenDocumentText
from odf.text import P
from PIL import Image, ImageDraw, ImageFont

OUTPUT_DIR = Path("sample_files")
OUTPUT_DIR.mkdir(exist_ok=True)

def generate_docx():
    doc = Document()
    doc.add_heading('Test Document', 0)
    doc.add_paragraph('This is a test paragraph for DOCX conversion.')
    doc.save(OUTPUT_DIR / "test.docx")
    print("Generated test.docx")

def generate_pptx():
    prs = Presentation()
    slide_layout = prs.slide_layouts[0] # Title Slide
    slide = prs.slides.add_slide(slide_layout)
    title = slide.shapes.title
    subtitle = slide.placeholders[1]
    title.text = "Test Presentation"
    subtitle.text = "This is a test subtitle for PPTX conversion."
    
    slide_layout_content = prs.slide_layouts[1]
    slide2 = prs.slides.add_slide(slide_layout_content)
    slide2.shapes.title.text = "Content Slide"
    slide2.placeholders[1].text = "Bullet point 1\nBullet point 2"

    prs.save(OUTPUT_DIR / "test.pptx")
    print("Generated test.pptx")

def generate_xlsx():
    data = {
        "Name": ["Alice", "Bob", "Charlie"],
        "Age": [25, 30, 35],
        "City": ["New York", "London", "Paris"]
    }
    df = pd.DataFrame(data)
    df.to_excel(OUTPUT_DIR / "test.xlsx", index=False)
    print("Generated test.xlsx")

def generate_pdf():
    c = canvas.Canvas(str(OUTPUT_DIR / "test.pdf"))
    c.drawString(100, 750, "Test PDF Document")
    c.drawString(100, 700, "This is a test line for PDF conversion.")
    c.save()
    print("Generated test.pdf")

def generate_hwpx():
    # Minimal HWPX generation matching the namespaced structure the converter expects
    HP = "http://www.hancom.co.kr/hwpml/2011/paragraph"

    section_xml = (
        f'<sec xmlns:hp="{HP}">'
        f'  <hp:p>'
        f'    <hp:run>'
        f'      <hp:t>This is a test string for HWPX conversion.</hp:t>'
        f'    </hp:run>'
        f'  </hp:p>'
        f'</sec>'
    )

    hwpx_path = OUTPUT_DIR / "test.hwpx"
    with zipfile.ZipFile(hwpx_path, 'w') as z:
        z.writestr("Contents/section0.xml", section_xml)

    print("Generated test.hwpx (Minimal)")

def generate_epub():
    book = epub.EpubBook()
    book.set_identifier('id123456')
    book.set_title('Test Epub')
    book.set_language('en')
    
    c1 = epub.EpubHtml(title='Intro', file_name='chap_01.xhtml', lang='en')
    c1.content = '<h1>Introduction</h1><p>This is a test paragraph for EPUB conversion.</p>'
    
    book.add_item(c1)
    
    # Add required NCX and Nav files
    book.add_item(epub.EpubNcx())
    book.add_item(epub.EpubNav())
    
    book.spine = ['nav', c1]
    
    epub.write_epub(OUTPUT_DIR / "test.epub", book, {})
    print("Generated test.epub")

def generate_html():
    content = "<html><body><h1>Test HTML</h1><p>This is a test paragraph for HTML conversion.</p></body></html>"
    with open(OUTPUT_DIR / "test.html", "w", encoding="utf-8") as f:
        f.write(content)
    print("Generated test.html")

def generate_odt():
    textdoc = OpenDocumentText()
    p = P(text="This is a test paragraph for ODT conversion.")
    textdoc.text.addElement(p)
    textdoc.save(OUTPUT_DIR / "test.odt")
    print("Generated test.odt")

def generate_rtf():
    content = r"{\rtf1\ansi\deff0 {\fonttbl {\f0 Courier;}} \f0\fs20 This is a test paragraph for RTF conversion.}"
    with open(OUTPUT_DIR / "test.rtf", "w", encoding="utf-8") as f:
        f.write(content)
    print("Generated test.rtf")

def generate_txt():
    content = "This is a test paragraph for TXT conversion."
    with open(OUTPUT_DIR / "test.txt", "w", encoding="utf-8") as f:
        f.write(content)
    print("Generated test.txt")

def generate_image():
    # Create a simple image with text
    img = Image.new('RGB', (400, 100), color = (255, 255, 255))
    d = ImageDraw.Draw(img)
    # Use default font or load one if available (default is safer)
    d.text((10,10), "This is a test image text", fill=(0,0,0))
    img.save(OUTPUT_DIR / "test.png")
    print("Generated test.png")

def generate_all():
    generate_docx()
    generate_pptx()
    generate_xlsx()
    generate_pdf()
    generate_hwpx()
    generate_epub()
    generate_html()
    generate_odt()
    generate_rtf()
    generate_txt()
    generate_image()

if __name__ == "__main__":
    generate_all()
