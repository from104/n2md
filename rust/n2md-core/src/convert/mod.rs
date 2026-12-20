//! Rust 변환기 모음과 Python 브리지 대체(폴백) 연결.

pub mod hwp;
pub mod markitdown;
pub mod odt;
pub mod rtf;

use crate::{ConvertOptions, Converter, Error, Result, python};

/// 앞의 변환기가 실패하면 Python 브리지로 다시 시도한다.
/// 브리지까지 실패하면 두 오류를 함께 돌려준다.
pub struct WithFallback<C: Converter + 'static>(pub C);

impl<C: Converter + 'static> Converter for WithFallback<C> {
    fn name(&self) -> &str {
        self.0.name()
    }

    fn convert(&self, input: &str, opts: &ConvertOptions) -> Result<String> {
        // LLM 다듬기(--model)는 Python 판에만 있으므로 브리지로 보낸다
        if opts.model.is_some() {
            return python::bridge().convert(input, opts);
        }
        match self.0.convert(input, opts) {
            Ok(md) => Ok(md),
            Err(first) => {
                if std::env::var_os("N2MD_NO_FALLBACK").is_some() {
                    return Err(first);
                }
                python::bridge()
                    .convert(input, opts)
                    .map_err(|second| Error(format!("{first} / Python 대체 실패: {second}")))
            }
        }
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
