//! n2md CLI. Python 판 `main.py` 와 같은 인자를 받는다.
//!
//! ```text
//! n2md convert <INPUT_PATH> [--output <파일>] [--model <모델>]
//! ```

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use n2md_core::{ConvertOptions, extension_of, get_converter, is_url};

#[derive(Parser)]
#[command(
    name = "n2md",
    version,
    about = "n2md: 문서(HWP, PDF, DOCX, PPTX, XLSX, EPUB, ODT, RTF, 이미지, URL)를 Markdown 으로 변환"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// 파일 또는 URL 하나를 Markdown 으로 변환
    Convert {
        /// 입력 파일 경로 또는 URL
        input_path: String,
        /// 출력 Markdown 파일. 기본값: 입력 파일 이름.md
        #[arg(long)]
        output: Option<PathBuf>,
        /// LLM 다듬기에 쓸 모델: embedded, local, gemini-…, openrouter/<모델 ID>, <경로>.gguf (선택)
        #[arg(long)]
        model: Option<String>,
    },
    /// 내장 엔진용 다듬기 모델(Gemma 4 E2B Q3_K_M, 약 2.5GB)을 받는다. 이어받기·sha256 검증
    ModelDownload {
        /// 받기 전 확인을 묻지 않는다
        #[arg(long)]
        yes: bool,
    },
}

fn model_download(yes: bool) -> Result<String, String> {
    use n2md_core::convert::embedded::{
        DEFAULT_MODEL as M, Progress, download_model, existing_model, models_dir,
    };
    use std::io::Write;
    if let Some(p) = existing_model(&M) {
        return Ok(format!("이미 있음: {}", p.display()));
    }
    let dir = models_dir().ok_or("모델 폴더를 정하지 못함")?;
    eprintln!(
        "{} ({:.2}GB) 를 {} 에서 받아 {} 에 둔다.\n모델 라이선스 {}: {}",
        M.title,
        M.size as f64 / 1e9,
        M.url,
        dir.display(),
        M.license,
        M.license_url
    );
    if !yes {
        eprint!("받을까? [y/N] ");
        let mut a = String::new();
        std::io::stdin()
            .read_line(&mut a)
            .map_err(|e| e.to_string())?;
        if !a.trim().eq_ignore_ascii_case("y") {
            return Err("취소됨".into());
        }
    }
    let mut last = u64::MAX;
    let p = download_model(&M, |pr| {
        let (stage, done, total) = match pr {
            Progress::Download { done, total } => ("받는 중", done, total),
            Progress::Verify { done, total } => ("sha256 확인", done, total),
        };
        let pct = done * 100 / total.max(1);
        if pct != last {
            last = pct;
            eprint!("\r{stage} {pct}% ({:.2}GB)   ", done as f64 / 1e9);
            let _ = std::io::stderr().flush();
        }
        true
    })?;
    eprintln!();
    Ok(format!("받음: {}", p.display()))
}

fn url_output_name(url: &str) -> PathBuf {
    let after_scheme = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let path = after_scheme.split_once('/').map(|(_, p)| p).unwrap_or("");
    let path = path.split(['?', '#']).next().unwrap_or("");
    let mut name = path.trim_matches('/').replace('/', "_");
    if name.is_empty() {
        name = "webpage".into();
    }
    if !name.ends_with(".md") {
        name.push_str(".md");
    }
    PathBuf::from(name)
}

fn run(input: String, output: Option<PathBuf>, model: Option<String>) -> Result<String, String> {
    let opts = ConvertOptions {
        model,
        ..Default::default()
    };
    let (markdown, output) = if is_url(&input) {
        let out = output.unwrap_or_else(|| url_output_name(&input));
        (n2md_core::url_converter().convert(&input, &opts), out)
    } else {
        let path = PathBuf::from(&input);
        if !path.exists() {
            return Err(format!("파일 '{input}' 이(가) 없음"));
        }
        let ext = extension_of(&path);
        let conv = get_converter(&ext).ok_or(format!("지원하지 않는 형식: {ext}"))?;
        let out = output.unwrap_or_else(|| path.with_extension("md"));
        (conv.convert(&input, &opts), out)
    };
    let markdown = markdown.map_err(|e| format!("변환 실패: {e}"))?;
    // 출력 폴더가 없으면 만든다. 없을 때 실패하면 다듬기에 쓴 시간이 버려진다
    if let Some(dir) = output.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("저장 실패: {e}"))?;
    }
    std::fs::write(&output, markdown).map_err(|e| format!("저장 실패: {e}"))?;
    Ok(format!("완료: '{input}' -> '{}'", output.display()))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Cmd::Convert {
            input_path,
            output,
            model,
        } => match run(input_path, output, model) {
            Ok(msg) => {
                println!("{msg}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("오류: {e}");
                ExitCode::FAILURE
            }
        },
        Cmd::ModelDownload { yes } => match model_download(yes) {
            Ok(msg) => {
                println!("{msg}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("오류: {e}");
                ExitCode::FAILURE
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::url_output_name;

    #[test]
    fn url_names() {
        assert_eq!(
            url_output_name("https://a.com/"),
            std::path::PathBuf::from("webpage.md")
        );
        assert_eq!(
            url_output_name("https://a.com/x/y?q=1"),
            std::path::PathBuf::from("x_y.md")
        );
    }
}
