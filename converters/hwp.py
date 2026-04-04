import struct
import tempfile
import zlib
from pathlib import Path

import olefile
from markdownify import markdownify as md

from .base import BaseConverter

# HWP 5.0 tag IDs (offset from HWPTAG_BEGIN=16)
TAG_PARA_HEADER = 66
TAG_PARA_TEXT = 67
TAG_CTRL_HEADER = 71
TAG_LIST_HEADER = 72
TAG_TABLE = 77


class HwpConverter(BaseConverter):
    def convert(self, file_path: Path) -> str:
        """
        Convert HWP (legacy 5.0+) to Markdown.
        Primary: pyhwp (hwp5html) -> HTML -> markdownify
        Fallback: olefile direct binary parsing
        """
        result = self._convert_via_pyhwp(file_path)
        if result is not None:
            return result
        return self._convert_via_olefile(file_path)

    def _convert_via_pyhwp(self, file_path: Path) -> str | None:
        """Convert HWP to Markdown via pyhwp's HTML export + markdownify."""
        try:
            from hwp5.hwp5html import HTMLTransform
            from hwp5.xmlmodel import Hwp5File
        except ImportError:
            return None

        try:
            hwp5file = Hwp5File(str(file_path))
            try:
                transform = HTMLTransform()
                with tempfile.TemporaryDirectory() as tmpdir:
                    out_path = Path(tmpdir) / "output.html"
                    transform.transform(hwp5file, str(out_path))

                    if out_path.exists():
                        html_content = out_path.read_text(encoding="utf-8")
                        return md(
                            html_content,
                            heading_style="atx",
                            bullets="-",
                            strip=["img"],
                        ).strip()
            finally:
                hwp5file.close()
        except Exception:
            pass
        return None

    def _convert_via_olefile(self, file_path: Path) -> str:
        """Fallback: direct binary parsing via olefile + zlib with table support."""
        try:
            with olefile.OleFileIO(str(file_path)) as ole:
                if not ole.exists("FileHeader"):
                    return "[Error: Not a valid HWP file (missing FileHeader).]"

                header_data = ole.openstream("FileHeader").read()
                if header_data[:17] != b"HWP Document File":
                    return "[Error: Not a valid HWP 5.0+ file.]"

                attributes = struct.unpack("<I", header_data[36:40])[0]
                compressed = attributes & 0x01
                encrypted = attributes & 0x02

                if encrypted:
                    return "[Error: Encrypted HWP files are not supported.]"

                sections = [
                    s for s in ole.listdir()
                    if s[0] == "BodyText" and s[1].startswith("Section")
                ]
                sections.sort(key=lambda x: int(x[1][7:]))

                full_text = []

                for section in sections:
                    section_data = ole.openstream(section).read()

                    if compressed:
                        section_data = zlib.decompress(section_data, -15)

                    records = self._parse_records(section_data)
                    blocks = self._build_blocks(records)
                    full_text.extend(blocks)

                return "\n\n".join(filter(None, full_text))

        except Exception as e:
            return f"[Error converting HWP: {str(e)}]"

    def _parse_records(self, section_data: bytes) -> list[tuple]:
        """Parse binary section data into a list of (tag_id, level, data) tuples."""
        records = []
        i = 0
        while i < len(section_data):
            header = struct.unpack("<I", section_data[i : i + 4])[0]
            tag_id = header & 0x3FF
            level = (header >> 10) & 0x3FF
            size = (header >> 20) & 0xFFF

            if size == 0xFFF:
                size = struct.unpack("<I", section_data[i + 4 : i + 8])[0]
                i += 8
            else:
                i += 4

            record_data = section_data[i : i + size]
            i += size
            records.append((tag_id, level, record_data))
        return records

    def _extract_text(self, record_data: bytes) -> str:
        """Extract clean text from HWPTAG_PARA_TEXT record."""
        text = record_data.decode("utf-16le", errors="ignore")
        parsed = []
        skip = 0
        for char in text:
            if skip > 0:
                skip -= 1
                continue
            code = ord(char)
            if code < 32:
                if code in (1, 2, 3, 11, 12, 14, 15, 16, 17, 18, 21):
                    skip = 7
                elif code == 9:
                    parsed.append("\t")
                elif code == 10:
                    parsed.append("\n")
            else:
                parsed.append(char)
        return "".join(parsed)

    def _build_blocks(self, records: list[tuple]) -> list[str]:
        """Walk records and build text blocks, assembling tables from TABLE/LIST_HEADER/PARA_TEXT."""
        blocks = []
        idx = 0
        n = len(records)

        while idx < n:
            tag_id, level, data = records[idx]

            if tag_id == TAG_TABLE:
                # Parse table structure
                table_md, idx = self._parse_table(records, idx)
                if table_md:
                    blocks.append(table_md)
                continue

            if tag_id == TAG_PARA_TEXT and level == 1:
                # Top-level paragraph text (not inside a table)
                text = self._extract_text(data).strip()
                if text:
                    blocks.append(text)

            idx += 1

        return blocks

    def _parse_table(self, records: list[tuple], start_idx: int) -> tuple[str, int]:
        """Parse a TABLE record and its cell contents into a Markdown table.

        Returns (markdown_string, next_index).
        """
        _, table_level, table_data = records[start_idx]

        # TABLE record: offset 4 = rowCnt (uint16), offset 6 = colCnt (uint16)
        if len(table_data) < 8:
            return "", start_idx + 1

        row_cnt = struct.unpack("<H", table_data[4:6])[0]
        col_cnt = struct.unpack("<H", table_data[6:8])[0]

        if row_cnt == 0 or col_cnt == 0:
            return "", start_idx + 1

        # Collect cells with position info from LIST_HEADER
        # LIST_HEADER bytes 8-9: colAddr, 10-11: rowAddr
        idx = start_idx + 1
        n = len(records)
        cells = []  # list of (row, col, text_parts)
        current_cell = None  # (row, col, text_parts)

        while idx < n:
            tag_id, level, data = records[idx]

            if level <= table_level and tag_id not in (TAG_TABLE, TAG_LIST_HEADER):
                if tag_id == TAG_PARA_HEADER and level < table_level:
                    break
                if tag_id == TAG_CTRL_HEADER and level < table_level:
                    break

            if tag_id == TAG_LIST_HEADER and level == table_level:
                if current_cell is not None:
                    cells.append(current_cell)
                # Read cell position from LIST_HEADER
                if len(data) >= 12:
                    col_addr = struct.unpack("<H", data[8:10])[0]
                    row_addr = struct.unpack("<H", data[10:12])[0]
                else:
                    col_addr = len(cells) % col_cnt
                    row_addr = len(cells) // col_cnt
                current_cell = (row_addr, col_addr, [])
            elif tag_id == TAG_PARA_TEXT and current_cell is not None:
                text = self._extract_text(data).strip()
                if text:
                    current_cell[2].append(text)

            idx += 1

        if current_cell is not None:
            cells.append(current_cell)

        if not cells:
            return "", idx

        # Build grid with empty cells for merged areas
        grid = [[""] * col_cnt for _ in range(row_cnt)]
        for row_addr, col_addr, parts in cells:
            if 0 <= row_addr < row_cnt and 0 <= col_addr < col_cnt:
                text = " ".join(parts).replace("|", "\\|").replace("\n", " ")
                grid[row_addr][col_addr] = text

        # Build Markdown table
        lines = []
        lines.append("| " + " | ".join(grid[0]) + " |")
        lines.append("| " + " | ".join(["---"] * col_cnt) + " |")
        for row in grid[1:]:
            lines.append("| " + " | ".join(row) + " |")

        return "\n".join(lines), idx
