//! Tesseract OCR: 시스템에 설치된 `tesseract` 실행 파일을 하위 프로세스로 부른다.
//!
//! libtesseract 를 링크(leptess)하면 Windows 에서 vcpkg 로 tesseract·leptonica 를 빌드해
//! DLL 을 함께 배포해야 한다. 실행 파일 호출은 UB Mannheim 설치판(Python 판 안내와 같음)만
//! 있으면 되고, 없을 때도 n2md 자체는 뜬다. 그래서 CLI 호출을 쓴다.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use super::{guard, tidy};
use crate::{ConvertOptions, Converter, Error, Result};

/// Python 판과 같은 설치 안내
pub fn missing_message(file_name: &str) -> String {
    format!(
        "> **Warning**: Tesseract OCR is not found or not installed.\n\
         > Please install tesseract-ocr to enable image-to-text conversion.\n\
         > \n\
         > On Ubuntu: `sudo apt-get install tesseract-ocr tesseract-ocr-kor`\n\
         > On macOS: `brew install tesseract tesseract-lang`\n\
         > On Windows: Install from https://github.com/UB-Mannheim/tesseract/wiki\n\
         \nImage file: `{file_name}`\n"
    )
}

struct Tess {
    exe: PathBuf,
    langs: String,
    tessdata: Option<PathBuf>,
}

fn command(t: &Tess) -> Command {
    let mut c = Command::new(&t.exe);
    if let Some(d) = &t.tessdata {
        c.env("TESSDATA_PREFIX", d);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

fn find() -> Option<Tess> {
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Some(p) = std::env::var_os("N2MD_TESSERACT") {
        cands.push(p.into());
    }
    if cfg!(windows) {
        cands.push(r"C:\Program Files\Tesseract-OCR\tesseract.exe".into());
        cands.push(r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe".into());
    }
    cands.push("tesseract".into());
    // 사용자 tessdata (한글·한자 언어 팩) — Python 판과 같은 규칙
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let tessdata = home.map(|h| h.join("tessdata")).filter(|d| {
        std::env::var_os("TESSDATA_PREFIX").is_none()
            && std::fs::read_dir(d).is_ok_and(|mut it| {
                it.any(|e| {
                    e.is_ok_and(|e| e.path().extension().is_some_and(|x| x == "traineddata"))
                })
            })
    });
    for exe in cands {
        let mut t = Tess {
            exe,
            langs: String::new(),
            tessdata: tessdata.clone(),
        };
        let Ok(out) = command(&t).arg("--list-langs").output() else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        // 목록은 버전에 따라 stdout 또는 stderr 로 나온다
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let langs: Vec<&str> = text
            .lines()
            .skip_while(|l| !l.starts_with("List of"))
            .skip(1)
            .map(str::trim)
            .filter(|l| !l.is_empty() && *l != "osd")
            .collect();
        t.langs = if langs.is_empty() {
            "eng".into()
        } else {
            langs.join("+")
        };
        return Some(t);
    }
    None
}

fn tess() -> Option<&'static Tess> {
    static T: OnceLock<Option<Tess>> = OnceLock::new();
    T.get_or_init(find).as_ref()
}

pub fn available() -> bool {
    tess().is_some()
}

/// 그림 파일 하나를 OCR 한다.
pub fn ocr_file(image: &Path) -> Result<String> {
    let t = tess().ok_or_else(|| Error("tesseract 를 찾지 못함".into()))?;
    let out = command(t)
        .arg(image)
        .arg("stdout")
        .args(["-l", &t.langs])
        .output()
        .map_err(|e| Error(format!("tesseract 실행 실패: {e}")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(Error(format!(
            "tesseract 오류: {}",
            err.lines().last().unwrap_or("").trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// PNG 바이트를 임시 파일에 써서 OCR 한다.
pub fn ocr_png(png: &[u8]) -> Result<String> {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("n2md-ocr-{}-{n}.png", std::process::id()));
    std::fs::write(&tmp, png)?;
    let r = ocr_file(&tmp);
    let _ = std::fs::remove_file(&tmp);
    r
}

pub struct Image;

impl Converter for Image {
    fn name(&self) -> &str {
        "tesseract"
    }

    fn convert(&self, input: &str, _opts: &ConvertOptions) -> Result<String> {
        let path = Path::new(input);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !path.exists() {
            return Err(Error(format!("Image file not found: {name}")));
        }
        if !available() {
            return Ok(missing_message(&name));
        }
        guard("ocr", || {
            let text = ocr_file(path)?;
            if text.trim().is_empty() {
                Ok(format!("_No text detected in image: {name}_\n"))
            } else {
                Ok(tidy(&text))
            }
        })
    }
}
