//! markitdown-core (MIT, Microsoft markitdown 의 Rust 이식) 로 변환하는 형식.
//! DOCX·PPTX·XLSX·XLS·CSV·EPUB·HTML·TXT

use std::path::Path;

use markitdown_core::{Options, StreamInfo, convert};

use super::{guard, tidy};
use crate::{ConvertOptions, Converter, Error, Result};

pub struct Markitdown;

impl Converter for Markitdown {
    fn name(&self) -> &str {
        "markitdown"
    }

    fn convert(&self, input: &str, _opts: &ConvertOptions) -> Result<String> {
        let path = Path::new(input);
        let data = std::fs::read(path)?;
        let mut ext = crate::extension_of(path);
        if ext == ".htm" {
            ext = ".html".into();
        }
        let info = StreamInfo {
            extension: Some(ext),
            filename: path.file_name().map(|n| n.to_string_lossy().into_owned()),
            local_path: Some(input.to_string()),
            ..Default::default()
        };
        // 그림은 Python 판(mammoth)처럼 data URI 를 자르지 않고 그대로 둔다
        let opts = Options {
            keep_data_uris: true,
            ..Default::default()
        };
        let sheet = matches!(info.extension.as_deref(), Some(".xlsx" | ".xls"));
        guard("markitdown", || {
            convert(&data, &info, &opts)
                .map(|md| if sheet { clean_sheet_cells(&md) } else { md })
                .map(|md| tidy(&md))
                .map_err(|e| Error(e.to_string()))
        })
    }
}

/// 표 칸의 pandas 식 표기를 다듬는다: 빈 칸 "NaN" → "", 정수 "120.0" → "120".
pub fn clean_sheet_cells(md: &str) -> String {
    let fix = |cell: &str| -> String {
        let t = cell.trim();
        if t == "NaN" {
            return String::new();
        }
        if let Some(int) = t.strip_suffix(".0")
            && !int.is_empty()
            && int
                .trim_start_matches('-')
                .chars()
                .all(|c| c.is_ascii_digit())
        {
            return int.to_string();
        }
        t.to_string()
    };
    md.lines()
        .map(|l| {
            let t = l.trim();
            if t.starts_with('|') && t.ends_with('|') && !t.contains("---") && t.len() >= 2 {
                let cells: Vec<String> = t[1..t.len() - 1].split('|').map(fix).collect();
                format!("| {} |", cells.join(" | "))
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    #[test]
    fn sheet_cells() {
        assert_eq!(
            super::clean_sheet_cells("| 120.0 | NaN | 28.5 | -3.0 |"),
            "| 120 |  | 28.5 | -3 |"
        );
    }
}
