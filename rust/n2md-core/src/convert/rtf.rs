//! RTF: 서식 명령을 걷어내고 글자만 남긴다 (Python 판 striprtf 와 같은 방식).
//! `\ansicpg` 코드 페이지(예: 949)와 `\uN` 유니코드를 처리한다.

use encoding_rs::Encoding;

use super::{guard, tidy};
use crate::{ConvertOptions, Converter, Result};

pub struct Rtf;

/// 글자를 내지 않는 대상(destination). striprtf 목록에서 자주 쓰는 것을 추렸다.
const SKIP_DESTINATIONS: &[&str] = &[
    "aftncn",
    "aftnsep",
    "aftnsepc",
    "annotation",
    "atnauthor",
    "atndate",
    "atnicn",
    "atnid",
    "atnparent",
    "atnref",
    "atntime",
    "atrfend",
    "atrfstart",
    "author",
    "background",
    "bkmkend",
    "bkmkstart",
    "blipuid",
    "buptim",
    "category",
    "colorschememapping",
    "colortbl",
    "comment",
    "company",
    "creatim",
    "datafield",
    "datastore",
    "defchp",
    "defpap",
    "do",
    "doccomm",
    "docvar",
    "dptxbxtext",
    "ebcend",
    "ebcstart",
    "factoidname",
    "falt",
    "fchars",
    "ffdeftext",
    "ffentrymcr",
    "ffexitmcr",
    "ffformat",
    "ffhelptext",
    "ffl",
    "ffname",
    "ffstattext",
    "file",
    "filetbl",
    "fldinst",
    "fldtype",
    "fname",
    "fontemb",
    "fontfile",
    "fonttbl",
    "footer",
    "footerf",
    "footerl",
    "footerr",
    "footnote",
    "formfield",
    "ftncn",
    "ftnsep",
    "ftnsepc",
    "g",
    "generator",
    "gridtbl",
    "header",
    "headerf",
    "headerl",
    "headerr",
    "hl",
    "hlfr",
    "hlinkbase",
    "hlloc",
    "hlsrc",
    "hsv",
    "htmltag",
    "info",
    "keycode",
    "keywords",
    "latentstyles",
    "lchars",
    "levelnumbers",
    "leveltext",
    "lfolevel",
    "linkval",
    "list",
    "listlevel",
    "listname",
    "listoverride",
    "listoverridetable",
    "listpicture",
    "liststylename",
    "listtable",
    "listtext",
    "lsdlockedexcept",
    "mailmerge",
    "manager",
    "mmath",
    "mmathPr",
    "nesttableprops",
    "nextfile",
    "nonesttables",
    "objalias",
    "objclass",
    "objdata",
    "object",
    "objname",
    "objsect",
    "objtime",
    "oldcprops",
    "oldpprops",
    "oldsprops",
    "oldtprops",
    "oleclsid",
    "operator",
    "panose",
    "password",
    "passwordhash",
    "pgp",
    "pgptbl",
    "picprop",
    "pict",
    "pn",
    "pnseclvl",
    "pntext",
    "pntxta",
    "pntxtb",
    "printim",
    "private",
    "propname",
    "protend",
    "protstart",
    "protusertbl",
    "pxe",
    "result",
    "revtbl",
    "revtim",
    "rsidtbl",
    "rxe",
    "shp",
    "shpgrp",
    "shpinst",
    "shppict",
    "shprslt",
    "shptxt",
    "sn",
    "sp",
    "staticval",
    "stylesheet",
    "subject",
    "sv",
    "svb",
    "tc",
    "template",
    "themedata",
    "title",
    "txe",
    "ud",
    "upr",
    "userprops",
    "wgrffmtfilter",
    "windowcaption",
    "writereservation",
    "writereservhash",
    "xe",
    "xform",
    "xmlattrname",
    "xmlattrvalue",
    "xmlclose",
    "xmlname",
    "xmlnstbl",
    "xmlopen",
];

fn encoding_for(codepage: i32) -> &'static Encoding {
    let label = match codepage {
        65001 => "utf-8".to_string(),
        949 => "euc-kr".into(),
        932 => "shift_jis".into(),
        936 => "gbk".into(),
        950 => "big5".into(),
        n => format!("windows-{n}"),
    };
    Encoding::for_label(label.as_bytes()).unwrap_or(encoding_rs::WINDOWS_1252)
}

#[derive(Clone, Copy)]
struct State {
    skip: bool,
    uc: usize,
}

pub fn rtf_to_text(data: &[u8]) -> String {
    let mut out = String::new();
    let mut pending: Vec<u8> = Vec::new(); // \'hh 바이트 묶음
    let mut enc = encoding_rs::WINDOWS_1252;
    let mut stack: Vec<State> = Vec::new();
    let mut st = State { skip: false, uc: 1 };
    let mut skip_chars = 0usize; // \uN 뒤에 건너뛸 대체 글자 수
    let mut i = 0;

    let flush = |pending: &mut Vec<u8>, out: &mut String, enc: &'static Encoding| {
        if !pending.is_empty() {
            let (s, _, _) = enc.decode(pending);
            out.push_str(&s);
            pending.clear();
        }
    };

    while i < data.len() {
        let b = data[i];
        match b {
            b'{' => {
                flush(&mut pending, &mut out, enc);
                stack.push(st);
                i += 1;
            }
            b'}' => {
                flush(&mut pending, &mut out, enc);
                st = stack.pop().unwrap_or(st);
                i += 1;
            }
            b'\\' => {
                i += 1;
                let Some(&c) = data.get(i) else { break };
                if c == b'\'' {
                    // \'hh
                    let hex = data
                        .get(i + 1..i + 3)
                        .and_then(|h| std::str::from_utf8(h).ok());
                    let byte = hex.and_then(|h| u8::from_str_radix(h, 16).ok());
                    i += 3;
                    if skip_chars > 0 {
                        skip_chars -= 1;
                    } else if let (Some(v), false) = (byte, st.skip) {
                        pending.push(v);
                    }
                    continue;
                }
                if !c.is_ascii_alphabetic() {
                    i += 1;
                    if st.skip {
                        continue;
                    }
                    flush(&mut pending, &mut out, enc);
                    match c {
                        b'\\' | b'{' | b'}' => out.push(c as char),
                        b'~' => out.push('\u{a0}'),
                        b'_' => out.push('-'),
                        b'*' => st.skip = true,
                        b'\n' | b'\r' => out.push('\n'),
                        _ => {}
                    }
                    continue;
                }
                let ws = i;
                while i < data.len() && data[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let word = std::str::from_utf8(&data[ws..i]).unwrap_or("");
                let ps = i;
                if i < data.len() && (data[i] == b'-' || data[i].is_ascii_digit()) {
                    i += 1;
                    while i < data.len() && data[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let param: Option<i32> = std::str::from_utf8(&data[ps..i])
                    .ok()
                    .and_then(|p| p.parse().ok());
                if i < data.len() && data[i] == b' ' {
                    i += 1;
                }
                if SKIP_DESTINATIONS.contains(&word) {
                    st.skip = true;
                    continue;
                }
                match word {
                    "ansicpg" => {
                        if let Some(cp) = param {
                            enc = encoding_for(cp);
                        }
                    }
                    "uc" => st.uc = param.unwrap_or(1).max(0) as usize,
                    "u" if !st.skip => {
                        flush(&mut pending, &mut out, enc);
                        if let Some(mut n) = param {
                            if n < 0 {
                                n += 65536;
                            }
                            if let Some(ch) = char::from_u32(n as u32) {
                                out.push(ch);
                            }
                        }
                        skip_chars = st.uc;
                    }
                    _ if st.skip => {}
                    "par" | "line" | "sect" | "page" | "row" => {
                        flush(&mut pending, &mut out, enc);
                        out.push('\n');
                    }
                    "tab" | "cell" => {
                        flush(&mut pending, &mut out, enc);
                        out.push('\t');
                    }
                    "emdash" => out.push('—'),
                    "endash" => out.push('–'),
                    "bullet" => out.push('•'),
                    "lquote" => out.push('‘'),
                    "rquote" => out.push('’'),
                    "ldblquote" => out.push('“'),
                    "rdblquote" => out.push('”'),
                    _ => {}
                }
            }
            b'\r' | b'\n' => i += 1,
            _ => {
                i += 1;
                if skip_chars > 0 {
                    skip_chars -= 1;
                    continue;
                }
                if !st.skip {
                    flush(&mut pending, &mut out, enc);
                    // 7비트 밖 바이트는 코드 페이지로 해석
                    if b < 0x80 {
                        out.push(b as char);
                    } else {
                        pending.push(b);
                    }
                }
            }
        }
    }
    flush(&mut pending, &mut out, enc);
    out
}

impl Converter for Rtf {
    fn name(&self) -> &str {
        "rtf"
    }

    fn convert(&self, input: &str, _opts: &ConvertOptions) -> Result<String> {
        let data = std::fs::read(input)?;
        guard("rtf", || {
            let text = rtf_to_text(&data);
            let lines: Vec<&str> = text.lines().map(str::trim).collect();
            Ok(tidy(&lines.join("\n\n").replace("\n\n\n\n", "\n\n")))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::rtf_to_text;

    #[test]
    fn basic() {
        let rtf = br"{\rtf1\ansi\ansicpg949\deff0{\fonttbl{\f0 Gulim;}}\f0 \'c7\'d1\'b1\'db \u54620?\par Hi\{x\}}";
        assert_eq!(rtf_to_text(rtf), "한글 한\nHi{x}");
    }
}
