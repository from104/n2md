//! n2md 변환 핵심부.
//!
//! - [`Converter`]: 입력 파일 하나를 Markdown 문자열로 바꾸는 인터페이스
//! - [`get_converter`]: 확장자 → 변환기 매핑 (Python `main.get_converter` 대응)
//! - [`convert_file`]: 변환 + 저장 위치 계산 + 이름 충돌 회피 (GUI·CLI 공용)
//!
//! | 확장자 | 변환기 |
//! |---|---|
//! | .hwp .hwpx | rhwp |
//! | .docx .pptx .xlsx .xls .csv .epub .html .htm .txt | markitdown-core |
//! | .odt | 자체 구현 (content.xml) |
//! | .rtf | 자체 구현 (striprtf 방식) |
//! | .pdf | unpdf, 글자가 적으면 Tesseract OCR |
//! | .png .jpg .jpeg .tiff .bmp | Tesseract OCR (시스템 실행 파일) |
//! | URL | 받아서 markitdown-core HTML 변환 |
//!
//! `--model` 이 있으면 변환 뒤 Gemini 로 다듬는다. Python 브리지는 `N2MD_PY_FALLBACK=1` 일 때만
//! Rust 변환 실패 시 대체 경로로 쓴다.

pub mod convert;
pub mod python;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// GUI 가 다루는 확장자 (gui_qt.py SUPPORTED_EXTENSIONS 와 같은 순서).
pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    ".pdf", ".docx", ".hwp", ".hwpx", ".pptx", ".xlsx", ".xls", ".csv", ".epub", ".html", ".htm",
    ".odt", ".rtf", ".png", ".jpg", ".jpeg",
];

use convert::Pipeline;

static HWP: Pipeline<convert::hwp::Rhwp> = Pipeline(convert::hwp::Rhwp);
static MARKITDOWN: Pipeline<convert::markitdown::Markitdown> =
    Pipeline(convert::markitdown::Markitdown);
static ODT: Pipeline<convert::odt::Odt> = Pipeline(convert::odt::Odt);
static RTF: Pipeline<convert::rtf::Rtf> = Pipeline(convert::rtf::Rtf);
static PDF: Pipeline<convert::pdf::Pdf> = Pipeline(convert::pdf::Pdf);
static IMAGE: Pipeline<convert::ocr::Image> = Pipeline(convert::ocr::Image);
static URL: Pipeline<convert::markitdown::Url> = Pipeline(convert::markitdown::Url);

#[derive(Debug, Clone)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Default)]
pub struct ConvertOptions {
    /// LLM 다듬기 모델 이름 (Python 판 --model). None 이면 다듬지 않는다.
    pub model: Option<String>,
    /// 로컬 LLM 서버 주소. None 이면 `N2MD_LLM_URL` 또는 기본값.
    pub llm_url: Option<String>,
    /// 다듬기 경고를 모을 곳 (GUI 로그용). None 이면 stderr 로 낸다.
    pub warnings: Option<std::sync::Arc<std::sync::Mutex<Vec<String>>>>,
}

pub trait Converter: Send + Sync {
    /// 변환기 이름 (로그 표시용)
    fn name(&self) -> &str;
    /// 입력(파일 경로 또는 URL)을 Markdown 으로 바꾼다.
    fn convert(&self, input: &str, opts: &ConvertOptions) -> Result<String>;
}

/// 확장자(".pdf" 형식, 대소문자 무관)에 맞는 변환기. 지원하지 않으면 None.
pub fn get_converter(ext: &str) -> Option<&'static dyn Converter> {
    let ext = ext.to_ascii_lowercase();
    match ext.as_str() {
        ".hwp" | ".hwpx" => Some(&HWP),
        ".docx" | ".pptx" | ".xlsx" | ".xls" | ".csv" | ".epub" | ".html" | ".htm" | ".txt" => {
            Some(&MARKITDOWN)
        }
        ".odt" => Some(&ODT),
        ".rtf" => Some(&RTF),
        ".pdf" => Some(&PDF),
        ".png" | ".jpg" | ".jpeg" | ".tiff" | ".bmp" => Some(&IMAGE),
        _ => None,
    }
}

/// URL(http/https) 변환기
pub fn url_converter() -> &'static dyn Converter {
    &URL
}

pub fn is_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

/// 경로의 확장자를 ".xxx" 소문자로.
pub fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|e| format!(".{}", e.to_string_lossy().to_ascii_lowercase()))
        .unwrap_or_default()
}

/// 같은 이름이 있으면 "이름 (1).md", "이름 (2).md" … (gui_qt.get_unique_filename)
pub fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let parent = path.parent().unwrap_or(Path::new(""));
    (1..)
        .map(|n| parent.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .expect("무한 반복자")
}

/// 파일 하나를 변환해 `output_dir` 에 저장하고, 저장한 파일 이름을 돌려준다.
///
/// `base_input_dir` 가 있고 `keep_tree` 이면 입력 폴더 기준 하위 경로를 출력 폴더에 그대로 만든다.
pub fn convert_file(
    input: &Path,
    output_dir: &Path,
    base_input_dir: Option<&Path>,
    keep_tree: bool,
    opts: &ConvertOptions,
) -> Result<String> {
    let ext = extension_of(input);
    let conv = get_converter(&ext).ok_or_else(|| Error(format!("지원하지 않는 확장자: {ext}")))?;
    let markdown = conv.convert(&input.to_string_lossy(), opts)?;

    let mut target_dir = output_dir.to_path_buf();
    if let (Some(base), true) = (base_input_dir, keep_tree)
        && let Some(rel) = input.parent().and_then(|p| p.strip_prefix(base).ok())
    {
        target_dir = output_dir.join(rel);
    }
    fs::create_dir_all(&target_dir)?;
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let target = unique_path(&target_dir.join(format!("{stem}.md")));
    fs::write(&target, markdown)?;
    Ok(target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default())
}

/// 폴더에서 `exts` 확장자 파일을 모은다. `recursive` 이면 하위 폴더까지. 결과는 경로순 정렬.
pub fn collect_files(dir: &Path, exts: &[String], recursive: bool) -> Vec<PathBuf> {
    fn walk(dir: &Path, exts: &[String], recursive: bool, out: &mut Vec<PathBuf>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for entry in rd.flatten() {
            let path = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                if recursive {
                    walk(&path, exts, recursive, out);
                }
            } else if path.is_file() && exts.iter().any(|e| *e == extension_of(&path)) {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, exts, recursive, &mut out);
    out.sort();
    out
}

/// 경로 표시 줄이기 (gui_qt.truncate_path). 글자 수 기준.
pub fn truncate_path(path: &str, max_len: usize) -> String {
    let len = path.chars().count();
    if len <= max_len {
        return path.to_string();
    }
    let parts: Vec<_> = Path::new(path).components().collect();
    if parts.len() >= 3 {
        let p = Path::new("...")
            .join(parts[parts.len() - 2].as_os_str())
            .join(parts[parts.len() - 1].as_os_str());
        let short = p.to_string_lossy().into_owned();
        if short.chars().count() <= max_len {
            return short;
        }
    }
    let tail: String = path.chars().skip(len - (max_len - 3)).collect();
    format!("...{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping() {
        assert_eq!(get_converter(".HWP").unwrap().name(), "rhwp");
        assert_eq!(get_converter(".pdf").unwrap().name(), "unpdf");
        assert_eq!(get_converter(".JPG").unwrap().name(), "tesseract");
        assert!(get_converter(".md").is_none());
    }

    #[test]
    fn truncate() {
        assert_eq!(truncate_path("/a/b", 50), "/a/b");
        let long = format!("/home/{}/문서 모음/한글 문서.hwpx", "x".repeat(60));
        assert_eq!(truncate_path(&long, 50), ".../문서 모음/한글 문서.hwpx");
    }

    #[test]
    fn unique() {
        let d = std::env::temp_dir().join(format!("n2md-core-test-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let p = d.join("한글.md");
        assert_eq!(unique_path(&p), p);
        fs::write(&p, "").unwrap();
        assert_eq!(unique_path(&p), d.join("한글 (1).md"));
        fs::remove_dir_all(&d).unwrap();
    }
}
