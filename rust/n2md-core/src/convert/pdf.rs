//! PDF: unpdf (MIT) 로 Markdown 을 뽑는다. 쪽당 글자가 적으면(스캔 문서) 쪽을 그림으로
//! 그려 Tesseract OCR 로 넘긴다 (Python 판 pymupdf4llm + OCR 대체와 같은 규칙).

use std::path::Path;

use unpdf::parser::raster::RasterOptions;
use unpdf::render::RenderOptions;
use unpdf::{ParseOptions, PdfParser};

use super::{guard, ocr, tidy};
use crate::{ConvertOptions, Converter, Error, Result};

pub struct Pdf;

/// 그림 참조·Markdown 기호·공백을 뺀 글자가 쪽당 20자 미만이면 스캔 문서로 본다.
pub fn is_text_sparse(md: &str, pages: usize) -> bool {
    let mut count = 0usize;
    let mut rest = md;
    // ![..](..) 제거
    let mut text = String::with_capacity(md.len());
    while let Some(i) = rest.find("![") {
        text.push_str(&rest[..i]);
        match rest[i..].find(')') {
            Some(j) => rest = &rest[i + j + 1..],
            None => {
                rest = "";
            }
        }
    }
    text.push_str(rest);
    for c in text.chars() {
        if !matches!(c, '#' | '-' | '*' | '_') && !c.is_whitespace() {
            count += 1;
        }
    }
    (count as f64) / (pages.max(1) as f64) < 20.0
}

/// unpdf 가 글머리표·번호를 따로 떨어진 글자로 보고 2열 표로 만드는 경우를 목록으로 되돌린다.
/// 첫 열이 모두 비었거나 목록 기호뿐이거나, 둘째 열이 문장 부호뿐인 2열 표만 대상이다.
pub fn untable_lists(md: &str) -> String {
    let is_marker = |s: &str| {
        let t = s.trim();
        t.is_empty()
            || matches!(
                t,
                "•" | "·" | "-" | "*" | "‧" | "◦" | "○" | "●" | "■" | "□" | "▪" | "※"
            )
            || (t.ends_with(['.', ')'])
                && t[..t.len() - 1].chars().all(|c| c.is_ascii_digit())
                && t.len() > 1)
    };
    let is_punct = |s: &str| {
        let t = s.trim();
        !t.is_empty()
            && t.chars()
                .all(|c| matches!(c, '.' | ',' | '!' | '?' | '。' | ':' | ';'))
    };
    let mut out: Vec<String> = Vec::new();
    for block in md.split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        let rows: Vec<Vec<&str>> = lines
            .iter()
            .filter(|l| !l.trim_start().starts_with("| ---") && !l.trim_start().starts_with("|---"))
            .map(|l| {
                let t = l.trim();
                if t.len() >= 2 && t.starts_with('|') && t.ends_with('|') {
                    t[1..t.len() - 1].split('|').collect()
                } else {
                    Vec::new()
                }
            })
            .collect();
        let list_like = !rows.is_empty()
            && rows
                .iter()
                .all(|r| r.len() == 2 && (is_marker(r[0]) || is_punct(r[1])))
            && rows.iter().any(|r| is_marker(r[0]));
        if !list_like {
            out.push(block.to_string());
            continue;
        }
        let mut items = Vec::new();
        let mut paras = Vec::new();
        for r in rows {
            let (a, b) = (r[0].trim(), r[1].trim());
            if is_marker(a) {
                let marker = if a.is_empty() || !a.chars().next().unwrap().is_ascii_digit() {
                    "-"
                } else {
                    a
                };
                items.push(format!("{marker} {b}"));
            } else {
                paras.push(format!("{a}{b}"));
            }
        }
        out.push(items.join("\n"));
        out.extend(paras);
    }
    out.join("\n\n")
}

fn ocr_pages(parser: &PdfParser, pages: u32) -> String {
    let opts = RasterOptions {
        dpi: 300.0,
        ..Default::default()
    };
    let mut parts = Vec::new();
    for p in 1..=pages {
        let body = match parser.render_page(p, &opts) {
            Ok(img) => match ocr::ocr_png(&img.to_png()) {
                Ok(t) if !t.trim().is_empty() => t.trim().to_string(),
                Ok(_) => "_No text detected._".into(),
                Err(e) => format!("_OCR failed: {e}_"),
            },
            Err(e) => format!("_OCR failed: {e}_"),
        };
        parts.push(format!("## Page {p}\n\n{body}"));
    }
    parts.join("\n\n")
}

/// 그림 자원 하나를 PNG 바이트로. JPEG 는 PNG 로 다시 쓰고, 읽지 못하는 형식(JPEG2000 등)은 None.
fn to_png(res: &unpdf::Resource) -> Option<Vec<u8>> {
    match res.mime_type.as_str() {
        "image/png" => Some(res.data.clone()),
        "image/jpeg" => {
            let img =
                image::load_from_memory_with_format(&res.data, image::ImageFormat::Jpeg).ok()?;
            let mut out = std::io::Cursor::new(Vec::new());
            img.write_to(&mut out, image::ImageFormat::Png).ok()?;
            Some(out.into_inner())
        }
        _ => None,
    }
}

/// PDF 안 그림을 Python 판(pymupdf4llm)처럼 `<이름>_images/<파일명>-<쪽-1>-<번호>.png` 로 저장하고
/// Markdown 의 그림 참조를 그 경로로 바꾼다. 경로는 입력 경로 기준이다(Python 판과 같음).
fn export_images(path: &Path, doc: &unpdf::Document, md: &str, prefix: &str) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let file = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let dir = path.with_file_name(format!("{stem}_images"));
    let mut md = md.to_string();
    let mut counts: std::collections::HashMap<u32, usize> = Default::default();
    for (id, res) in doc.resources() {
        let reference = format!("]({prefix}{id})");
        let saved = to_png(res).and_then(|png| {
            let page = res.page.unwrap_or(1).saturating_sub(1);
            let n = counts.entry(page).or_default();
            let target = dir.join(format!("{file}-{page}-{n}.png"));
            *n += 1;
            std::fs::create_dir_all(&dir).ok()?;
            std::fs::write(&target, png).ok()?;
            Some(target)
        });
        md = match saved {
            Some(t) => md.replace(
                &reference,
                &format!("]({})", t.to_string_lossy().replace('\\', "/")),
            ),
            // 저장하지 못한 그림은 참조 줄을 지운다
            None => md
                .lines()
                .filter(|l| !l.contains(&reference))
                .collect::<Vec<_>>()
                .join("\n"),
        };
    }
    // 자원 목록에 없는 참조도 남기지 않는다
    md.lines()
        .filter(|l| !l.contains(&format!("]({prefix}")))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn pdf_to_markdown(path: &Path) -> Result<String> {
    let parser = PdfParser::open_with_options(path, ParseOptions::default().with_resources(true))
        .map_err(|e| Error(format!("PDF 열기 실패: {e}")))?;
    let pages = parser.page_count();
    let doc = parser
        .parse()
        .map_err(|e| Error(format!("PDF 해석 실패: {e}")))?;
    // 자원 id 와 겹치지 않을 자리표 접두어
    let prefix = "n2md-image://";
    let opts = RenderOptions {
        image_path_prefix: prefix.into(),
        ..Default::default()
    };
    let md = unpdf::render::to_markdown(&doc, &opts)
        .map_err(|e| Error(format!("PDF 변환 실패: {e}")))?;
    if !is_text_sparse(&md, pages as usize) {
        let md = export_images(path, &doc, &md, prefix);
        return Ok(tidy(&untable_lists(&md)));
    }
    if !ocr::available() {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let note = ocr::missing_message(&name);
        let md = export_images(path, &doc, &md, prefix);
        return Ok(if md.trim().is_empty() {
            note
        } else {
            tidy(&format!("{note}\n{md}"))
        });
    }
    Ok(ocr::with_korean_note(tidy(&ocr_pages(&parser, pages))))
}

impl Converter for Pdf {
    fn name(&self) -> &str {
        "unpdf"
    }

    fn convert(&self, input: &str, _opts: &ConvertOptions) -> Result<String> {
        guard("pdf", || pdf_to_markdown(Path::new(input)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse() {
        assert!(is_text_sparse("![a](b.png)\n\n# -\n", 1));
        assert!(!is_text_sparse(&"가".repeat(30), 1));
    }

    #[test]
    fn lists() {
        let md = "## 목표\n\n|  | 자립 |\n| --- | --- |\n|  | 권익 |\n| 1. | 첫째 |\n| 끝맺음 문단 | . |\n\n| 구분 | 목표 |\n| --- | --- |\n| 상담 | 120 |";
        assert_eq!(
            untable_lists(md),
            "## 목표\n\n- 자립\n- 권익\n1. 첫째\n\n끝맺음 문단.\n\n| 구분 | 목표 |\n| --- | --- |\n| 상담 | 120 |"
        );
    }
}
