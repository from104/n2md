import typer
import os
from pathlib import Path
from typing import Optional
from rich.console import Console
from rich.progress import Progress, SpinnerColumn, TextColumn

from converters import (
    PDFConverter,
    DocxConverter,
    HwpConverter,
    HwpxConverter,
    PptxConverter,
    ExcelConverter,
    EbookConverter,
    WebConverter,
    OdfConverter,
    RtfConverter,
    ImageConverter
)

# Initialize Typer app and Rich console
app = typer.Typer(help="n2md: Convert documents (HWP, PDF, DOCX, PPTX, XLSX, EPUB, ODT, RTF, Images, URL) to Markdown.")
console = Console()

def llm_polish(markdown_text: str, model_name: Optional[str] = None) -> str:
    """Polishes the markdown text using Gemini API."""
    api_key = os.environ.get("GEMINI_API_KEY")
    if not api_key:
        console.print("[yellow]Warning:[/yellow] GEMINI_API_KEY not found in environment. Skipping polish.")
        return markdown_text

    if not model_name:
        model_name = "gemini-1.5-flash"

    try:
        from google import genai
        client = genai.Client(api_key=api_key)
        response = client.models.generate_content(
            model=model_name,
            contents=(
                "You are a professional document editor. Your task is to polish the following Markdown text. "
                "Fix any formatting errors, improve readability, and ensure consistency, but do not change the core meaning. "
                "Return ONLY the polished Markdown text.\n\n"
                "--- START OF MARKDOWN ---\n"
                f"{markdown_text}\n"
                "--- END OF MARKDOWN ---"
            )
        )
        if response.text:
            return response.text
    except ImportError:
        console.print("[yellow]Warning:[/yellow] google-genai package not installed. Skipping polish.")
    except Exception as e:
        console.print(f"[bold red]LLM Polish Error:[/bold red] {e}")

    return markdown_text

def is_url(path: str) -> bool:
    return path.startswith("http://") or path.startswith("https://")

def get_converter(extension: str):
    extension = extension.lower()

    if extension == ".pdf":
        return PDFConverter()
    elif extension == ".docx":
        return DocxConverter()
    elif extension == ".hwp":
        return HwpConverter()
    elif extension == ".hwpx":
        return HwpxConverter()
    elif extension == ".pptx":
        return PptxConverter()
    elif extension in [".xlsx", ".xls", ".csv"]:
        return ExcelConverter()
    elif extension == ".epub":
        return EbookConverter()
    elif extension in [".html", ".htm"]:
        return WebConverter()
    elif extension == ".odt":
        return OdfConverter()
    elif extension == ".rtf":
        return RtfConverter()
    elif extension in [".png", ".jpg", ".jpeg", ".tiff", ".bmp"]:
        return ImageConverter()

    return None

@app.command()
def convert(
    input_path: str = typer.Argument(..., help="Path to the input file or URL"),
    output: Optional[Path] = typer.Option(None, help="Path to the output Markdown file. Defaults to input_filename.md"),
    model: Optional[str] = typer.Option(None, help="Name of the LLM model to use for polishing (optional).")
):
    """Convert a document file or URL to Markdown."""

    if is_url(input_path):
        converter = WebConverter()
        if output is None:
            from urllib.parse import urlparse
            parsed = urlparse(input_path)
            path_part = parsed.path.strip("/").replace("/", "_") or "webpage"
            if not path_part.endswith(".md"):
                path_part += ".md"
            output = Path(path_part)
        target_desc = input_path
    else:
        input_file_path = Path(input_path)
        if not input_file_path.exists():
            console.print(f"[bold red]Error:[/bold red] File '{input_path}' not found.")
            raise typer.Exit(code=1)

        converter = get_converter(input_file_path.suffix)
        if not converter:
            console.print(f"[bold red]Error:[/bold red] Unsupported file format: {input_file_path.suffix}")
            raise typer.Exit(code=1)

        if output is None:
            output = input_file_path.with_suffix(".md")
        target_desc = input_file_path.name

    with Progress(
        SpinnerColumn(),
        TextColumn("[progress.description]{task.description}"),
        transient=True,
    ) as progress:
        task = progress.add_task(f"Converting {target_desc}...", total=None)

        try:
            markdown_output = converter.convert(input_path if is_url(input_path) else Path(input_path))
        except Exception as e:
            progress.stop()
            console.print(f"[bold red]Conversion Failed:[/bold red] {e}")
            raise typer.Exit(code=1)

        if model:
            progress.update(task, description=f"Polishing with {model}...")
            markdown_output = llm_polish(markdown_output, model)

    try:
        with open(output, "w", encoding="utf-8") as f:
            f.write(markdown_output)
        console.print(f"[bold green]Success![/bold green] Converted '{target_desc}' -> '{output}'")
    except Exception as e:
        console.print(f"[bold red]Error saving file:[/bold red] {e}")
        raise typer.Exit(code=1)

if __name__ == "__main__":
    app()
