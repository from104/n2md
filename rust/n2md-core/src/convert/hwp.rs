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
            blocks.push(block.to_string());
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
        guard("rhwp", || {
            let core = DocumentCore::from_bytes(&data)
                .map_err(|e| Error(format!("HWP 읽기 실패: {e}")))?;
            let pages = (0..core.page_count())
                .map(|i| {
                    core.extract_page_markdown_native(i)
                        .map_err(|e| Error(format!("HWP {}쪽 변환 실패: {e}", i + 1)))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(merge_pages(&pages))
        })
    }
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
}
