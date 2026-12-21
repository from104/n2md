//! HWP 5.0 / HWPX: rhwp (MIT) 의 쪽별 Markdown 내보내기를 이어 붙이고 다듬는다.
//!
//! rhwp 는 렌더 트리에서 쪽마다 Markdown 을 뽑는다. 여러 쪽에 걸친 표는 쪽마다 표 전체가
//! 다시 나오므로, 이미 낸 표와 똑같은 표 블록은 버린다. 쪽 번호 꼬리말("- 3 -")과
//! 그림 자리표(`[[RHWP_IMAGE:n]]`)도 지운다 (Python 판도 그림을 내보내지 않는다).

use std::collections::HashSet;

use rhwp::document_core::DocumentCore;

use super::{guard, tidy};
use crate::{ConvertOptions, Converter, Error, Result};

pub struct Rhwp;

fn is_page_number(block: &str) -> bool {
    let t = block.trim();
    let Some(inner) = t.strip_prefix('-').and_then(|s| s.strip_suffix('-')) else {
        return false;
    };
    let inner = inner.trim();
    !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit())
}

fn is_image_token(line: &str) -> bool {
    let t = line.trim();
    t.starts_with("[[RHWP_IMAGE:") && t.ends_with("]]")
}

/// rhwp 는 한 덩어리 안의 HWP 문단을 줄바꿈 하나로 잇는다. Markdown 에서는 그런 줄들이
/// 한 문단으로 합쳐 보이므로 문단 사이에 빈 줄을 넣는다. 표 행끼리는 그대로 둔다.
fn split_paragraphs(block: &str) -> String {
    let mut out = String::new();
    let mut prev_row = false;
    for (i, line) in block.lines().enumerate() {
        let row = line.trim_start().starts_with('|');
        if i > 0 {
            out.push_str(if row && prev_row { "\n" } else { "\n\n" });
        }
        out.push_str(line);
        prev_row = row;
    }
    out
}

/// 쪽별 Markdown 들을 하나로 합친다.
pub fn merge_pages(pages: &[String]) -> String {
    let mut seen_tables: HashSet<String> = HashSet::new();
    let mut blocks: Vec<String> = Vec::new();
    for page in pages {
        for block in page.split("\n\n") {
            let block: String = block
                .lines()
                .filter(|l| !is_image_token(l) && !is_page_number(l))
                .collect::<Vec<_>>()
                .join("\n");
            let block = block.trim_matches('\n');
            if block.trim().is_empty() || is_page_number(block) {
                continue;
            }
            if block.starts_with('|') && !seen_tables.insert(block.to_string()) {
                continue;
            }
            blocks.push(split_paragraphs(block));
        }
    }
    tidy(&blocks.join("\n\n"))
}

impl Converter for Rhwp {
    fn name(&self) -> &str {
        "rhwp"
    }

    fn convert(&self, input: &str, _opts: &ConvertOptions) -> Result<String> {
        let data = std::fs::read(input)?;
        let is_hwpx = input.to_ascii_lowercase().ends_with(".hwpx");
        let r = guard("rhwp", || {
            let core = DocumentCore::from_bytes(&data)
                .map_err(|e| Error(format!("HWP 읽기 실패: {e}")))?;
            let pages = (0..core.page_count())
                .map(|i| {
                    core.extract_page_markdown_native(i)
                        .map_err(|e| Error(format!("HWP {}쪽 변환 실패: {e}", i + 1)))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(merge_pages(&pages))
        });
        match r {
            // rhwp 가 못 읽는 단순 HWPX(본문 XML 만 있는 파일 등)는 글자만 뽑는다
            Err(e) if is_hwpx => hwpx_plain_text(&data)
                .map_err(|e2| Error(format!("{e} / 단순 HWPX 읽기 실패: {e2}"))),
            r => r,
        }
    }
}

/// HWPX 의 Contents/section*.xml 에서 문단(hp:p)별 글자(hp:t)만 뽑는다.
pub fn hwpx_plain_text(data: &[u8]) -> Result<String> {
    use quick_xml::events::Event;
    use std::io::Read;
    let mut zip =
        zip::ZipArchive::new(std::io::Cursor::new(data)).map_err(|e| Error(e.to_string()))?;
    let mut sections: Vec<String> = (0..zip.len())
        .filter_map(|i| {
            zip.by_index_raw(i)
                .ok()
                .and_then(|f| f.name().ok().map(|n| n.to_string()))
        })
        .filter(|n| n.starts_with("Contents/section") && n.ends_with(".xml"))
        .collect();
    sections.sort_by_key(|n| {
        n.trim_start_matches("Contents/section")
            .trim_end_matches(".xml")
            .parse::<u32>()
            .unwrap_or(u32::MAX)
    });
    if sections.is_empty() {
        return Err(Error("Contents/section*.xml 없음".into()));
    }
    let mut paras: Vec<String> = Vec::new();
    for name in sections {
        let mut xml = String::new();
        zip.by_name(&name)
            .map_err(|e| Error(e.to_string()))?
            .read_to_string(&mut xml)?;
        let mut reader = quick_xml::Reader::from_str(&xml);
        let mut stack: Vec<String> = Vec::new(); // 열린 hp:p 마다 글자 묶음
        let mut in_t = 0usize;
        loop {
            match reader.read_event().map_err(|e| Error(e.to_string()))? {
                Event::Start(e) => match e.local_name().as_ref() {
                    b"p" => stack.push(String::new()),
                    b"t" => in_t += 1,
                    _ => {}
                },
                Event::End(e) => match e.local_name().as_ref() {
                    b"p" => {
                        if let Some(t) = stack.pop() {
                            let t = t.trim().to_string();
                            if !t.is_empty() {
                                paras.push(t);
                            }
                        }
                    }
                    b"t" => in_t = in_t.saturating_sub(1),
                    _ => {}
                },
                Event::Text(t) if in_t > 0 => {
                    if let (Some(cur), Ok(s)) = (stack.last_mut(), t.xml10_content()) {
                        cur.push_str(&s);
                    }
                }
                Event::GeneralRef(r) if in_t > 0 => {
                    let s = match &*String::from_utf8_lossy(r.as_ref()) {
                        "amp" => "&",
                        "lt" => "<",
                        "gt" => ">",
                        "quot" => "\"",
                        "apos" => "'",
                        _ => "",
                    };
                    if let Some(cur) = stack.last_mut() {
                        cur.push_str(s);
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
    }
    Ok(tidy(&paras.join("\n\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge() {
        let pages = vec![
            "제목\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n- 1 -".to_string(),
            "| a | b |\n| --- | --- |\n| 1 | 2 |\n\n[[RHWP_IMAGE:1]]\n\n본문\n- 2 -".to_string(),
        ];
        assert_eq!(
            merge_pages(&pages),
            "제목\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n본문\n"
        );
        assert!(!is_page_number("- 가 -"));
    }

    #[test]
    fn paragraphs_get_blank_lines() {
        assert_eq!(
            split_paragraphs("1. 요약\n첫 문단\n둘째 문단"),
            "1. 요약\n\n첫 문단\n\n둘째 문단"
        );
        assert_eq!(
            split_paragraphs("앞\n| a |\n| --- |\n| 1 |\n뒤"),
            "앞\n\n| a |\n| --- |\n| 1 |\n\n뒤"
        );
    }
}
