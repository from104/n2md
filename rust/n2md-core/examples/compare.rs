//! Rust 변환기와 Python 판(main.py) 출력을 비교한다.
//!
//! ```text
//! N2MD_PYTHON=../.venv/bin/python cargo run --release --example compare -- <출력 폴더> <파일...>
//! ```
//! 출력 폴더에 `<이름>.rust.md`, `<이름>.py.md` 를 쓰고, 표준 출력으로 비교 표(Markdown)를 낸다.
//! - 단어 일치: 기호를 뺀 단어 묶음의 Dice 계수 (1.00 = 같은 단어들)
//! - 표·제목·목록·그림: 표 줄, `#` 제목, 목록 항목, `![` 그림 수

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use n2md_core::{ConvertOptions, Converter, extension_of, get_converter, python};

#[derive(Default)]
struct Stats {
    bytes: usize,
    table_rows: usize,
    headings: usize,
    list_items: usize,
    images: usize,
}

fn stats(md: &str) -> Stats {
    let mut s = Stats {
        bytes: md.len(),
        ..Default::default()
    };
    for l in md.lines() {
        let t = l.trim_start();
        if t.starts_with('|') && !t.contains("---") {
            s.table_rows += 1;
        } else if t.starts_with('#') {
            s.headings += 1;
        } else if t.starts_with("- ")
            || t.starts_with("* ")
            || t.starts_with("+ ")
            || t.split_once(". ")
                .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        {
            s.list_items += 1;
        }
        s.images += l.matches("![").count();
    }
    s
}

fn words(md: &str) -> HashMap<String, usize> {
    let mut m = HashMap::new();
    for w in md.split(|c: char| !c.is_alphanumeric()) {
        if !w.is_empty() && w != "br" {
            *m.entry(w.to_lowercase()).or_insert(0) += 1;
        }
    }
    m
}

fn dice(a: &str, b: &str) -> f64 {
    let (wa, wb) = (words(a), words(b));
    let common: usize = wa
        .iter()
        .map(|(k, v)| (*v).min(*wb.get(k).unwrap_or(&0)))
        .sum();
    let total: usize = wa.values().sum::<usize>() + wb.values().sum::<usize>();
    if total == 0 {
        1.0
    } else {
        2.0 * common as f64 / total as f64
    }
}

fn main() {
    // 순수 Rust 결과를 재려고 대체 경로를 끈다
    unsafe { std::env::set_var("N2MD_NO_FALLBACK", "1") };
    let mut args = std::env::args().skip(1);
    let out_dir = args.next().expect("출력 폴더");
    std::fs::create_dir_all(&out_dir).unwrap();
    let opts = ConvertOptions::default();
    println!(
        "| 파일 | 변환기 | Rust 시간 | Py 시간 | 크기 R/P | 단어 일치 | 표 줄 R/P | 제목 R/P | 목록 R/P | 그림 R/P |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for f in args {
        let p = Path::new(&f);
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let Some(conv) = get_converter(&extension_of(p)) else {
            println!("| {name} | 없음 | | | | | | | | |");
            continue;
        };
        let t = Instant::now();
        let rust = conv.convert(&f, &opts);
        let rt = t.elapsed();
        let t = Instant::now();
        let py = python::bridge().convert(&f, &opts);
        let pt = t.elapsed();
        let (r, py) = match (rust, py) {
            (Ok(r), Ok(py)) => (r, py),
            (r, py) => {
                let e = |x: &Result<String, n2md_core::Error>| match x {
                    Ok(_) => "성공".to_string(),
                    Err(e) => format!("실패: {}", e.0.chars().take(60).collect::<String>()),
                };
                println!(
                    "| {name} | {} | Rust {} | Py {} | | | | | | |",
                    conv.name(),
                    e(&r),
                    e(&py)
                );
                if let Ok(md) = &r {
                    std::fs::write(format!("{out_dir}/{name}.rust.md"), md).unwrap();
                }
                if let Ok(md) = &py {
                    std::fs::write(format!("{out_dir}/{name}.py.md"), md).unwrap();
                }
                continue;
            }
        };
        std::fs::write(format!("{out_dir}/{name}.rust.md"), &r).unwrap();
        std::fs::write(format!("{out_dir}/{name}.py.md"), &py).unwrap();
        let (a, b) = (stats(&r), stats(&py));
        println!(
            "| {name} | {} | {:.0}ms | {:.0}ms | {}/{} | {:.2} | {}/{} | {}/{} | {}/{} | {}/{} |",
            conv.name(),
            rt.as_secs_f64() * 1000.0,
            pt.as_secs_f64() * 1000.0,
            a.bytes,
            b.bytes,
            dice(&r, &py),
            a.table_rows,
            b.table_rows,
            a.headings,
            b.headings,
            a.list_items,
            b.list_items,
            a.images,
            b.images,
        );
    }
}
