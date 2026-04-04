import zipfile
import lxml.etree as ET
from pathlib import Path
from .base import BaseConverter

HP = "http://www.hancom.co.kr/hwpml/2011/paragraph"
HH = "http://www.hancom.co.kr/hwpml/2011/head"


class HwpxConverter(BaseConverter):
    def convert(self, file_path: Path) -> str:
        try:
            with zipfile.ZipFile(file_path, "r") as z:
                styles = self._parse_styles(z)

                section_files = sorted(
                    [f for f in z.namelist() if f.endswith(".xml") and "Contents/section" in f]
                )

                blocks = []
                for sf in section_files:
                    with z.open(sf) as f:
                        tree = ET.parse(f)
                        root = tree.getroot()
                        blocks.extend(self._parse_element(root, styles))

                return "\n\n".join(filter(None, blocks))
        except Exception as e:
            return f"[Error parsing HWPX: {e}]"

    def _parse_styles(self, z: zipfile.ZipFile) -> dict:
        """Parse header.xml to build styleId -> outline level mapping."""
        styles = {}
        for name in z.namelist():
            if name.endswith("header.xml") and "Contents" in name:
                with z.open(name) as f:
                    tree = ET.parse(f)
                    root = tree.getroot()
                    for style in root.iter(f"{{{HH}}}style"):
                        style_id = style.get("id")
                        outline = style.get("outlineLevel")
                        if style_id is not None and outline is not None:
                            try:
                                level = int(outline)
                                if level >= 0:
                                    styles[f"style:{style_id}"] = level
                            except ValueError:
                                pass
                    for idx, pp in enumerate(root.iter(f"{{{HH}}}paraPr")):
                        outline = pp.get("outlineLevel")
                        if outline is not None:
                            try:
                                level = int(outline)
                                if level >= 0:
                                    styles[f"paraPr:{idx}"] = level
                            except ValueError:
                                pass
                break
        return styles

    def _parse_element(self, elem, styles: dict) -> list[str]:
        """Recursively parse element, collecting paragraphs and tables."""
        blocks = []
        for child in elem:
            tag = ET.QName(child.tag).localname if child.tag else ""
            if tag == "p":
                # A paragraph may contain nested tables inside it
                p_blocks = self._parse_paragraph_with_tables(child, styles)
                blocks.extend(p_blocks)
            elif tag == "tbl":
                blocks.append(self._parse_table(child))
            else:
                blocks.extend(self._parse_element(child, styles))
        return blocks

    def _parse_paragraph_with_tables(self, p_elem, styles: dict) -> list[str]:
        """Parse a paragraph, extracting both its text and any nested tables."""
        results = []

        # Collect direct text from <hp:run>/<hp:t> that are NOT inside a <hp:tbl>
        text = self._extract_direct_text(p_elem)
        if text.strip():
            formatted = self._format_paragraph(text.strip(), p_elem, styles)
            if formatted:
                results.append(formatted)

        # Find nested tables within this paragraph
        for tbl in p_elem.iter(f"{{{HP}}}tbl"):
            table_md = self._parse_table(tbl)
            if table_md:
                results.append(table_md)

        return results

    def _extract_direct_text(self, p_elem) -> str:
        """Extract text from <hp:t> in <hp:run> children, excluding text inside nested tables."""
        parts = []
        tbl_tag = f"{{{HP}}}tbl"
        run_tag = f"{{{HP}}}run"
        t_tag = f"{{{HP}}}t"

        for run in p_elem.iterchildren(run_tag):
            for t_elem in run.iterchildren(t_tag):
                if t_elem.text:
                    parts.append(t_elem.text)

        if not parts:
            # Some paragraphs have <hp:t> directly without <hp:run> wrapper
            # but we must skip any <hp:t> inside <hp:tbl>
            table_elems = set()
            for tbl in p_elem.iter(tbl_tag):
                for desc in tbl.iter():
                    table_elems.add(desc)

            for t_elem in p_elem.iter(t_tag):
                if t_elem not in table_elems and t_elem.text:
                    parts.append(t_elem.text)

        return "".join(parts)

    def _format_paragraph(self, text: str, p_elem, styles: dict) -> str:
        style_id = p_elem.get("styleIDRef")
        para_pr_id = p_elem.get("paraPrIDRef")

        heading_level = None
        if style_id and f"style:{style_id}" in styles:
            heading_level = styles[f"style:{style_id}"]
        elif para_pr_id and f"paraPr:{para_pr_id}" in styles:
            heading_level = styles[f"paraPr:{para_pr_id}"]

        if heading_level is not None and 0 <= heading_level <= 6:
            prefix = "#" * (heading_level + 1)
            return f"{prefix} {text}"

        # Check for list items
        for _ in p_elem.iter(f"{{{HP}}}autoNum"):
            return f"1. {text}"
        return text

    def _parse_table(self, tbl_elem) -> str:
        """Parse <hp:tbl> into Markdown table, inserting blanks for merged cells."""
        col_cnt = int(tbl_elem.get("colCnt", "0"))
        if col_cnt == 0:
            return ""

        rows = []
        for tr in tbl_elem.iterchildren(f"{{{HP}}}tr"):
            row = [""] * col_cnt
            for tc in tr.iterchildren(f"{{{HP}}}tc"):
                addr = tc.find(f".//{{{HP}}}cellAddr")
                col_idx = int(addr.get("colAddr", "0")) if addr is not None else None
                if col_idx is None or col_idx >= col_cnt:
                    continue
                cell_text = self._extract_cell_text(tc)
                cell_text = cell_text.replace("|", "\\|").replace("\n", " ").strip()
                row[col_idx] = cell_text
            rows.append(row)

        if not rows:
            return ""

        lines = []
        lines.append("| " + " | ".join(rows[0]) + " |")
        lines.append("| " + " | ".join(["---"] * col_cnt) + " |")
        for row in rows[1:]:
            lines.append("| " + " | ".join(row) + " |")

        return "\n".join(lines)

    def _extract_cell_text(self, tc_elem) -> str:
        """Extract text from a table cell (tc > subList > p > run > t)."""
        parts = []
        for t_elem in tc_elem.iter(f"{{{HP}}}t"):
            if t_elem.text:
                parts.append(t_elem.text)
        return " ".join(parts)
