//! ODT (OpenDocument Text): content.xml 의 제목·문단·목록·표를 Markdown 으로 옮긴다.

use std::io::Read;

use quick_xml::events::Event;
use quick_xml::reader::Reader;

use super::{guard, tidy};
use crate::{ConvertOptions, Converter, Error, Result};

pub struct Odt;

#[derive(Default, Debug)]
struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<Child>,
}

#[derive(Debug)]
enum Child {
    El(Node),
    Text(String),
}

impl Node {
    fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn elements(&self) -> impl Iterator<Item = &Node> {
        self.children.iter().filter_map(|c| match c {
            Child::El(n) => Some(n),
            Child::Text(_) => None,
        })
    }
}

fn parse(xml: &str) -> Result<Node> {
    let mut reader = Reader::from_str(xml);
    let mut stack = vec![Node::default()];
    let start = |e: &quick_xml::events::BytesStart| Node {
        name: String::from_utf8_lossy(e.name().as_ref()).into_owned(),
        attrs: e
            .attributes()
            .flatten()
            .map(|a| {
                (
                    String::from_utf8_lossy(a.key.as_ref()).into_owned(),
                    a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                        .map(|v| v.into_owned())
                        .unwrap_or_default(),
                )
            })
            .collect(),
        children: Vec::new(),
    };
    loop {
        match reader
            .read_event()
            .map_err(|e| Error(format!("ODT XML 오류: {e}")))?
        {
            Event::Start(e) => stack.push(start(&e)),
            Event::Empty(e) => {
                let n = start(&e);
                stack.last_mut().unwrap().children.push(Child::El(n));
            }
            Event::End(_) => {
                let n = stack.pop().unwrap();
                match stack.last_mut() {
                    Some(parent) => parent.children.push(Child::El(n)),
                    None => return Ok(n),
                }
            }
            Event::Text(t) => {
                let s = t
                    .xml10_content()
                    .map(|c| c.into_owned())
                    .unwrap_or_default();
                stack.last_mut().unwrap().children.push(Child::Text(s));
            }
            Event::GeneralRef(r) => {
                let name = String::from_utf8_lossy(r.as_ref()).into_owned();
                let s = match name.as_str() {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => "",
                };
                stack
                    .last_mut()
                    .unwrap()
                    .children
                    .push(Child::Text(s.into()));
            }
            Event::CData(t) => {
                let s = String::from_utf8_lossy(&t).into_owned();
                stack.last_mut().unwrap().children.push(Child::Text(s));
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(stack.into_iter().next().unwrap_or_default())
}

/// 문단 안 글자 (span·링크·공백·탭·줄바꿈 처리, 주석·각주 본문은 뺀다)
fn inline_text(n: &Node, out: &mut String) {
    for c in &n.children {
        match c {
            Child::Text(t) => out.push_str(t),
            Child::El(e) => match e.name.as_str() {
                "text:s" => {
                    let count = e
                        .attr("text:c")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(1usize);
                    out.push_str(&" ".repeat(count));
                }
                "text:tab" => out.push('\t'),
                "text:line-break" => out.push_str("  \n"),
                "office:annotation" | "text:note" | "draw:frame" => {}
                _ => inline_text(e, out),
            },
        }
    }
}

fn para_text(n: &Node) -> String {
    let mut s = String::new();
    inline_text(n, &mut s);
    s.trim().to_string()
}

fn cell_text(cell: &Node) -> String {
    let mut parts = Vec::new();
    collect_paras(cell, &mut parts);
    parts.join(" <br> ").replace('|', "\\|")
}

fn collect_paras(n: &Node, out: &mut Vec<String>) {
    for e in n.elements() {
        match e.name.as_str() {
            "text:p" | "text:h" => {
                let t = para_text(e);
                if !t.is_empty() {
                    out.push(t);
                }
            }
            _ => collect_paras(e, out),
        }
    }
}

fn table(t: &Node, out: &mut Vec<String>) {
    let mut rows: Vec<Vec<String>> = Vec::new();
    fn walk(n: &Node, rows: &mut Vec<Vec<String>>) {
        for e in n.elements() {
            match e.name.as_str() {
                "table:table-row" => {
                    let mut row = Vec::new();
                    for c in e.elements() {
                        if c.name == "table:table-cell" || c.name == "table:covered-table-cell" {
                            let repeat = c
                                .attr("table:number-columns-repeated")
                                .and_then(|v| v.parse().ok())
                                .unwrap_or(1usize)
                                .min(64);
                            let text = cell_text(c);
                            for _ in 0..repeat {
                                row.push(text.clone());
                            }
                        }
                    }
                    rows.push(row);
                }
                "table:table-header-rows" | "table:table-rows" | "table:table-row-group" => {
                    walk(e, rows)
                }
                _ => {}
            }
        }
    }
    walk(t, &mut rows);
    // 끝의 빈 칸 정리 후 열 수 맞추기
    let width = rows
        .iter()
        .map(|r| r.iter().rposition(|c| !c.is_empty()).map_or(0, |i| i + 1))
        .max()
        .unwrap_or(0);
    if width == 0 {
        return;
    }
    let mut lines = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let cells: Vec<&str> = (0..width)
            .map(|j| r.get(j).map_or("", String::as_str))
            .collect();
        lines.push(format!("| {} |", cells.join(" | ")));
        if i == 0 {
            lines.push(format!("| {} |", vec!["---"; width].join(" | ")));
        }
    }
    out.push(lines.join("\n"));
}

fn list(l: &Node, depth: usize, out: &mut Vec<String>) {
    let mut lines = Vec::new();
    fn items(l: &Node, depth: usize, lines: &mut Vec<String>) {
        for item in l
            .elements()
            .filter(|e| e.name == "text:list-item" || e.name == "text:list-header")
        {
            let mut first = true;
            for e in item.elements() {
                match e.name.as_str() {
                    "text:p" | "text:h" => {
                        let t = para_text(e);
                        if t.is_empty() {
                            continue;
                        }
                        let indent = "  ".repeat(depth);
                        if first {
                            lines.push(format!("{indent}- {t}"));
                            first = false;
                        } else {
                            lines.push(format!("{indent}  {t}"));
                        }
                    }
                    "text:list" => items(e, depth + 1, lines),
                    _ => {}
                }
            }
        }
    }
    items(l, depth, &mut lines);
    if !lines.is_empty() {
        out.push(lines.join("\n"));
    }
}

fn body(n: &Node, out: &mut Vec<String>) {
    for e in n.elements() {
        match e.name.as_str() {
            "text:h" => {
                let level = e
                    .attr("text:outline-level")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1usize);
                let t = para_text(e);
                if !t.is_empty() {
                    out.push(format!("{} {t}", "#".repeat(level.clamp(1, 6))));
                }
            }
            "text:p" => {
                let t = para_text(e);
                if !t.is_empty() {
                    out.push(t);
                }
            }
            "text:list" => list(e, 0, out),
            "table:table" => table(e, out),
            "text:section" | "office:text" | "office:body" | "text:index-body" => body(e, out),
            "text:table-of-content" | "text:alphabetical-index" | "text:illustration-index" => {
                if let Some(b) = e.elements().find(|c| c.name == "text:index-body") {
                    body(b, out);
                }
            }
            _ => {}
        }
    }
}

pub fn odt_to_markdown(data: &[u8]) -> Result<String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data))
        .map_err(|e| Error(format!("ODT 열기 실패: {e}")))?;
    let mut xml = String::new();
    zip.by_name("content.xml")
        .map_err(|e| Error(format!("ODT content.xml 없음: {e}")))?
        .read_to_string(&mut xml)?;
    let root = parse(&xml)?;
    let mut blocks = Vec::new();
    for top in root.elements() {
        // office:document-content > office:body > office:text
        if let Some(b) = top.elements().find(|e| e.name == "office:body") {
            body(b, &mut blocks);
        }
    }
    Ok(tidy(&blocks.join("\n\n")))
}

impl Converter for Odt {
    fn name(&self) -> &str {
        "odt"
    }

    fn convert(&self, input: &str, _opts: &ConvertOptions) -> Result<String> {
        let data = std::fs::read(input)?;
        guard("odt", || odt_to_markdown(&data))
    }
}
