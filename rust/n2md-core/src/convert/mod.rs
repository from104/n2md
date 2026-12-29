//! Rust 변환기 모음과 Python 브리지 대체(폴백) 연결.

pub mod embedded;
pub mod hwp;
pub mod llm;
pub mod markitdown;
pub mod ocr;
pub mod odt;
pub mod pdf;
pub mod rtf;

use crate::{ConvertOptions, Converter, Error, Result, python};

/// Python 브리지를 대체 경로로 쓸지 (`N2MD_PY_FALLBACK=1`). 기본은 쓰지 않는다.
pub fn python_fallback_enabled() -> bool {
    std::env::var("N2MD_PY_FALLBACK").is_ok_and(|v| !v.is_empty() && v != "0")
}

/// Rust 변환 뒤 `--model` 이 있으면 LLM 다듬기를 한다.
/// `N2MD_PY_FALLBACK` 이 켜져 있으면 Rust 변환 실패 시 Python 브리지로 다시 시도한다.
pub struct Pipeline<C: Converter + 'static>(pub C);

impl<C: Converter + 'static> Converter for Pipeline<C> {
    fn name(&self) -> &str {
        self.0.name()
    }

    fn convert(&self, input: &str, opts: &ConvertOptions) -> Result<String> {
        let plain = ConvertOptions::default();
        match self.0.convert(input, &plain) {
            Ok(md) => {
                if let Some(w) = ocr::notice(&md) {
                    warn(opts, w.into());
                }
                match opts.model.as_deref().filter(|m| !m.trim().is_empty()) {
                    Some(model) => {
                        let (out, w) = llm::polish(&md, model, opts.llm_url.as_deref());
                        if let Some(w) = w {
                            warn(opts, w);
                        }
                        Ok(out)
                    }
                    None => Ok(md),
                }
            }
            Err(first) if python_fallback_enabled() => python::bridge()
                .convert(input, opts)
                .map_err(|second| Error(format!("{first} / Python 대체 실패: {second}"))),
            Err(e) => Err(e),
        }
    }
}

/// 변환은 됐지만 알려야 할 것을 남긴다. 받을 곳이 없으면 표준 오류로 보낸다.
fn warn(opts: &ConvertOptions, w: String) {
    match &opts.warnings {
        Some(sink) => sink.lock().unwrap().push(w),
        None => eprintln!("경고: {w}"),
    }
}

/// 패닉을 오류로 바꾼다 (외부 파서가 잘못된 입력에 패닉하는 경우 대비).
pub(crate) fn guard<T>(what: &str, f: impl FnOnce() -> Result<T>) -> Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(p) => {
            let msg = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "알 수 없는 패닉".into());
            Err(Error(format!("{what} 처리 중 오류: {msg}")))
        }
    }
}

/// 마크다운 뒷정리: 줄 끝 공백 제거, 빈 줄 3개 이상을 2개로, 끝 줄바꿈 하나.
pub(crate) fn tidy(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let mut blank = 0;
    for line in md.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line);
        out.push('\n');
    }
    let trimmed = out.trim_matches('\n');
    format!("{trimmed}\n")
}
