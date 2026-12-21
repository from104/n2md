//! sample_files 와 HWP 예제로 Rust 변환기(대체 경로 없이)를 확인한다.

use std::path::PathBuf;

use n2md_core::{ConvertOptions, extension_of, get_converter};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn convert(rel: &str) -> String {
    let p = repo().join(rel);
    let conv = get_converter(&extension_of(&p)).expect("변환기");
    assert_ne!(conv.name(), "python", "{rel} 은 Rust 변환기여야 함");
    conv.convert(&p.to_string_lossy(), &ConvertOptions::default())
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

#[test]
fn docx() {
    assert!(
        convert("sample_files/test.docx").contains("This is a test paragraph for DOCX conversion.")
    );
}

#[test]
fn pptx() {
    let md = convert("sample_files/test.pptx");
    assert!(md.contains("Test Presentation") && md.contains("Bullet point 2"));
}

#[test]
fn xlsx() {
    assert!(convert("sample_files/test.xlsx").contains("| Charlie | 35 | Paris |"));
}

#[test]
fn csv() {
    assert!(convert("sample_files/sample.csv").contains("| Diana | 28 | Seoul | Developer |"));
}

#[test]
fn epub() {
    assert!(
        convert("sample_files/test.epub").contains("This is a test paragraph for EPUB conversion.")
    );
}

#[test]
fn html() {
    assert!(convert("sample_files/test.html").contains("# Test HTML"));
}

#[test]
fn odt() {
    assert_eq!(
        convert("sample_files/test.odt"),
        "This is a test paragraph for ODT conversion.\n"
    );
}

#[test]
fn rtf() {
    assert_eq!(
        convert("sample_files/test.rtf"),
        "This is a test paragraph for RTF conversion.\n"
    );
}

#[test]
fn txt_korean() {
    assert!(
        convert("sample_files/sample_korean.txt")
            .contains("이것은 한글 텍스트 변환 테스트를 위한 문서입니다.")
    );
}

#[test]
fn hwp_and_hwpx() {
    // 예제 HWP 는 저장소에 올리지 않은 파일이라 없으면 건너뛴다
    if !repo().join("hwp 예제.hwp").exists() || !repo().join("hwpx 예제.hwpx").exists() {
        eprintln!("hwp 예제 파일 없음, 건너뜀");
        return;
    }
    let hwp = convert("hwp 예제.hwp");
    let hwpx = convert("hwpx 예제.hwpx");
    for md in [&hwp, &hwpx] {
        assert!(md.contains("운영 보고서"));
        assert!(md.contains("| 주체 | 구분 | 회기 |"));
        assert!(!md.contains("RHWP_IMAGE"));
        // 쪽마다 되풀이되던 표가 한 번만 남는다
        assert!(md.len() < 200_000, "길이 {}", md.len());
    }
}

#[test]
fn pdf() {
    assert!(convert("sample_files/test.pdf").contains("This is a test line for PDF conversion."));
}

#[test]
fn hwpx_minimal() {
    // rhwp 가 못 읽는 최소 HWPX 는 본문 글자만 뽑는다
    assert_eq!(
        convert("sample_files/test.hwpx"),
        "This is a test string for HWPX conversion.\n"
    );
}
