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

/// tesseract 가 없을 때 변환 결과에 쓰는 설치 안내
pub fn missing_message(file_name: &str) -> String {
    format!(
        "> **경고**: Tesseract OCR 을 찾지 못해 글자를 읽지 않았다.\n\
         > 한국어 언어팩과 함께 설치하면 그림·스캔 PDF 를 글로 바꾼다.\n\
         > \n\
         > - Debian·Ubuntu: `sudo apt install tesseract-ocr tesseract-ocr-kor`\n\
         > - Fedora: `sudo dnf install tesseract tesseract-langpack-kor`\n\
         > - macOS: `brew install tesseract tesseract-lang`\n\
         > - Windows: https://github.com/UB-Mannheim/tesseract/wiki 설치판, 언어에서 Korean 선택\n\
         \n그림 파일: `{file_name}`\n"
    )
}

/// 한국어 언어팩(kor)이 없을 때 변환 결과 앞에 붙이는 안내
pub fn korean_missing_message() -> String {
    "> **경고**: Tesseract 에 한국어 언어팩(kor)이 없어 한글을 제대로 읽지 못한다.\n\
     > Debian·Ubuntu `tesseract-ocr-kor`, Fedora `tesseract-langpack-kor`, \
     Windows 는 설치판을 다시 실행해 언어에서 Korean 을 고른다.\n"
        .into()
}

/// 변환 결과에 OCR 안내가 들어 있으면 그 까닭. 결과 파일을 열지 않아도 알 수 있게 경고로 올린다.
pub(crate) fn notice(md: &str) -> Option<&'static str> {
    [
        "Tesseract OCR 을 찾지 못해 글자를 읽지 않았다",
        "Tesseract 에 한국어 언어팩(kor)이 없어 한글을 제대로 읽지 못한다",
    ]
    .into_iter()
    .find(|t| md.contains(&format!("> **경고**: {t}")))
}

/// OCR 언어 고르기. 한국어를 앞에 두어야 한글 띄어쓰기가 맞는다(tesseract 는 앞 언어를 주 언어로 쓴다).
/// `wanted` 는 `N2MD_OCR_LANG` 값(`kor+eng+jpn` 꼴)이고 설치된 것만 남긴다.
/// 설치된 언어를 전부 켜면 느리고 오인식이 늘어서 기본은 `kor+eng` 만 쓴다.
fn pick_langs(installed: &[&str], wanted: Option<&str>) -> String {
    if let Some(w) = wanted {
        let v: Vec<&str> = w
            .split('+')
            .map(str::trim)
            .filter(|l| installed.contains(l))
            .collect();
        if !v.is_empty() {
            return v.join("+");
        }
    }
    let v: Vec<&str> = ["kor", "eng"]
        .into_iter()
        .filter(|l| installed.contains(l))
        .collect();
    if !v.is_empty() {
        v.join("+")
    } else {
        installed.first().copied().unwrap_or("eng").into()
    }
}

/// `--list-langs` 출력에서 언어 이름만 뽑는다(osd 제외).
fn parse_langs(text: &str) -> Vec<&str> {
    text.lines()
        .skip_while(|l| !l.starts_with("List of"))
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "osd")
        .collect()
}

/// 사용자 tessdata 는 TESSDATA_PREFIX 를 통째로 바꾸므로 eng 까지 갖춘 폴더만 쓴다.
fn usable_user_tessdata(dir: &Path) -> bool {
    dir.join("eng.traineddata").is_file()
}

struct Tess {
    exe: PathBuf,
    langs: String,
    tessdata: Option<PathBuf>,
    /// 한국어 언어팩이 없고 사용자가 언어를 따로 정하지도 않음
    no_korean: bool,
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
    let tessdata = home
        .map(|h| h.join("tessdata"))
        .filter(|d| std::env::var_os("TESSDATA_PREFIX").is_none() && usable_user_tessdata(d));
    let wanted = std::env::var("N2MD_OCR_LANG")
        .ok()
        .filter(|w| !w.trim().is_empty());
    for exe in cands {
        let mut t = Tess {
            exe,
            langs: String::new(),
            tessdata: tessdata.clone(),
            no_korean: false,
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
        let installed = parse_langs(&text);
        t.langs = pick_langs(&installed, wanted.as_deref());
        t.no_korean = wanted.is_none() && !installed.contains(&"kor");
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

/// tesseract 는 있지만 한국어 언어팩이 없다(`N2MD_OCR_LANG` 을 정했으면 묻지 않는다).
pub fn korean_missing() -> bool {
    tess().is_some_and(|t| t.no_korean)
}

/// 쓰는 OCR 언어(`kor+eng` 꼴). tesseract 가 없으면 None.
pub fn languages() -> Option<&'static str> {
    tess().map(|t| t.langs.as_str())
}

/// 한국어 언어팩이 없으면 안내를 앞에 붙인다.
pub fn with_korean_note(md: String) -> String {
    if korean_missing() {
        format!("{}\n{md}", korean_missing_message())
    } else {
        md
    }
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
                Ok(with_korean_note(tidy(&text)))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_matches_messages() {
        assert!(notice(&missing_message("a.png")).is_some_and(|n| n.contains("찾지 못해")));
        assert!(notice(&korean_missing_message()).is_some_and(|n| n.contains("kor")));
        assert_eq!(notice("Tesseract OCR 을 찾지 못해"), None);
    }

    #[test]
    fn korean_first() {
        // --list-langs 는 알파벳 순(eng, kor)이라도 kor 를 앞에 둔다
        assert_eq!(pick_langs(&["eng", "kor"], None), "kor+eng");
        assert_eq!(
            pick_langs(&["chi_sim", "eng", "jpn", "kor"], None),
            "kor+eng"
        );
    }

    #[test]
    fn fallback_without_korean() {
        assert_eq!(pick_langs(&["eng", "jpn"], None), "eng");
        assert_eq!(pick_langs(&["deu"], None), "deu");
        assert_eq!(pick_langs(&[], None), "eng");
    }

    #[test]
    fn env_override_keeps_installed_only() {
        let inst = ["eng", "jpn", "kor"];
        assert_eq!(pick_langs(&inst, Some("jpn+eng")), "jpn+eng");
        assert_eq!(pick_langs(&inst, Some(" kor + chi_sim ")), "kor");
        assert_eq!(pick_langs(&inst, Some("chi_sim")), "kor+eng");
    }

    #[test]
    fn parse_list_langs() {
        let out = "List of available languages in \"/x/\" (3):\neng\nkor\nosd\n";
        assert_eq!(parse_langs(out), vec!["eng", "kor"]);
    }

    #[test]
    fn user_tessdata_needs_eng() {
        let d = std::env::temp_dir().join(format!("n2md-tessdata-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("kor.traineddata"), b"").unwrap();
        assert!(!usable_user_tessdata(&d));
        std::fs::write(d.join("eng.traineddata"), b"").unwrap();
        assert!(usable_user_tessdata(&d));
        let _ = std::fs::remove_dir_all(&d);
    }
}
