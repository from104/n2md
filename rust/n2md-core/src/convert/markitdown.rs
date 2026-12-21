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
        let slides = info.extension.as_deref() == Some(".pptx");
        guard("markitdown", || {
            convert(&data, &info, &opts)
                .map(|md| if sheet { clean_sheet_cells(&md) } else { md })
                .map(|md| if slides { python_slides(&md) } else { md })
                .map(|md| tidy(&md))
                .map_err(|e| Error(e.to_string()))
        })
    }
}

pub struct Url;

impl Converter for Url {
    fn name(&self) -> &str {
        "url"
    }

    fn convert(&self, input: &str, _opts: &ConvertOptions) -> Result<String> {
        convert_url(input)
    }
}

/// 웹 페이지를 받아 Markdown 으로 바꾼다.
pub fn convert_url(url: &str) -> Result<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .build()
        .into();
    let mut resp = agent
        .get(url)
        .call()
        .map_err(|e| Error(format!("웹 페이지 받기 실패: {e}")))?;
    let data = resp
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| Error(format!("웹 페이지 읽기 실패: {e}")))?;
    let info = StreamInfo {
        extension: Some(".html".into()),
        url: Some(url.to_string()),
        ..Default::default()
    };
    guard("markitdown", || {
        convert(
            &data,
            &info,
            &Options {
                keep_data_uris: true,
                ..Default::default()
            },
        )
        .map(|md| tidy(&md))
        .map_err(|e| Error(e.to_string()))
    })
}

/// markitdown 의 슬라이드 구분(`<!-- Slide number: N -->` + `# 제목`)을 Python 판 형식
/// (`## Slide N` / `### 제목` / `---`)으로 바꾼다.
pub fn python_slides(md: &str) -> String {
    let mut slides: Vec<(String, Vec<String>)> = Vec::new();
    let mut head: Vec<String> = Vec::new();
    for line in md.lines() {
        if let Some(n) = line
            .trim()
            .strip_prefix("<!-- Slide number:")
            .and_then(|r| r.strip_suffix("-->"))
        {
            slides.push((n.trim().to_string(), Vec::new()));
            continue;
        }
        match slides.last_mut() {
            Some((_, body)) => body.push(line.to_string()),
            None => head.push(line.to_string()),
        }
    }
    if slides.is_empty() {
        return md.to_string();
    }
    let mut out: Vec<String> = Vec::new();
    if !head.join("").trim().is_empty() {
        out.push(head.join("\n").trim().to_string());
    }
    for (n, body) in slides {
        let mut lines = vec![format!("## Slide {n}")];
        let mut titled = false;
        for l in body {
            match l.strip_prefix("# ") {
                Some(t) if !titled => {
                    lines.push(format!("### {t}"));
                    titled = true;
                }
                _ => lines.push(l),
            }
        }
        out.push(format!("{}\n\n---", lines.join("\n").trim_end()));
    }
    out.join("\n\n")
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
    fn slides() {
        let md =
            "<!-- Slide number: 1 -->\n# 제목\n본문\n\n<!-- Slide number: 2 -->\n# 둘\n| a |\n";
        assert_eq!(
            super::python_slides(md),
            "## Slide 1\n### 제목\n본문\n\n---\n\n## Slide 2\n### 둘\n| a |\n\n---"
        );
    }

    #[test]
    fn sheet_cells() {
        assert_eq!(
            super::clean_sheet_cells("| 120.0 | NaN | 28.5 | -3.0 |"),
            "| 120 |  | 28.5 | -3 |"
        );
    }
}
