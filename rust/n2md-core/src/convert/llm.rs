//! LLM 다듬기. 두 백엔드를 둔다.
//!
//! - 로컬 (기본): OpenAI 호환 `/v1/chat/completions` (Ollama, llama.cpp `llama-server`, LM Studio 공통).
//!   주소 `N2MD_LLM_URL` (기본 `http://localhost:11434/v1`), 모델 `N2MD_LLM_MODEL` (기본 `gemma4:e2b`).
//!   모델은 앱에 넣지 않고 사용자가 띄운 서버를 쓴다.
//! - Gemini: `--model` 이 `gemini` 로 시작하면 쓴다. 키는 `GEMINI_API_KEY` 환경변수에서만 읽는다.
//!
//! `--model local` 이면 `N2MD_LLM_MODEL` 을, 그 밖의 이름이면 그 이름을 로컬 서버 모델로 쓴다.
//! 키는 파일·로그에 남기지 않는다. 실패하면 경고만 남기고 원문을 돌려준다 (Python 판 llm_polish 와 같음).

use serde_json::{Value, json};

/// Python 판 기본값(gemini-1.5-flash)은 Google 이 내렸다.
pub const DEFAULT_MODEL: &str = "gemini-2.5-flash";

fn prompt(md: &str) -> String {
    format!(
        "You are a professional document editor. Your task is to polish the following Markdown text. \
         Fix any formatting errors, improve readability, and ensure consistency, but do not change the core meaning. \
         Return ONLY the polished Markdown text.\n\n\
         --- START OF MARKDOWN ---\n{md}\n--- END OF MARKDOWN ---"
    )
}

/// 로컬 서버 기본 모델 (Gemma 4 E2B, Ollama 이름)
pub const DEFAULT_LOCAL_MODEL: &str = "gemma4:e2b";
pub const DEFAULT_LOCAL_URL: &str = "http://localhost:11434/v1";

/// 다듬은 결과와 경고(있으면)를 돌려준다.
/// `url` 은 로컬 서버 주소 (None 이면 `N2MD_LLM_URL` 또는 기본값).
pub fn polish(md: &str, model: &str, url: Option<&str>) -> (String, Option<String>) {
    let m = model.trim();
    if m.to_ascii_lowercase().starts_with("gemini") {
        polish_gemini(md, m)
    } else if m.eq_ignore_ascii_case("embedded") || m.to_ascii_lowercase().ends_with(".gguf") {
        super::embedded::polish(md, m)
    } else {
        let name = if m.is_empty() || m.eq_ignore_ascii_case("local") {
            std::env::var("N2MD_LLM_MODEL")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_LOCAL_MODEL.into())
        } else {
            m.to_string()
        };
        polish_local(md, &name, url)
    }
}

/// 변환 전에 다듬기를 쓸 수 있는지 본다. 쓸 수 없으면 까닭을 돌려준다.
/// 로컬 서버는 `/models` 에 응답이 오는지만 본다(상태 코드·모델 이름은 따지지 않는다).
pub fn preflight(model: &str, url: Option<&str>) -> Option<String> {
    let m = model.trim();
    let lower = m.to_ascii_lowercase();
    if lower.starts_with("gemini") {
        std::env::var("GEMINI_API_KEY")
            .map_or(true, |k| k.trim().is_empty())
            .then(|| "GEMINI_API_KEY 환경변수가 없다".into())
    } else if lower == "embedded" || lower.ends_with(".gguf") {
        super::embedded::find_model(m).is_none().then(|| {
            if lower == "embedded" {
                "내장 엔진의 모델 파일이 없다. \"모델 받기\"로 받아야 한다".into()
            } else {
                format!("모델 파일이 없다: {m}")
            }
        })
    } else {
        let base = local_base(url);
        // Windows 는 닫힌 포트 하나를 알아내는 데 2초쯤 걸리고 localhost 는 주소가 둘이다
        agent(8)
            .get(format!("{}/models", base.trim_end_matches('/')))
            .call()
            .err()
            .map(|e| {
                format!(
                    "로컬 LLM 서버({base})에 연결하지 못했다 ({}). 서버를 켜거나 다른 엔진을 골라야 한다",
                    err_kind(&e)
                )
            })
    }
}

fn local_base(url: Option<&str>) -> String {
    url.map(str::trim)
        .filter(|u| !u.is_empty())
        .map(String::from)
        .or_else(|| std::env::var("N2MD_LLM_URL").ok())
        .unwrap_or_else(|| DEFAULT_LOCAL_URL.into())
}

fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(timeout_secs)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// 로컬 소형 모델용 지시. 내용을 바꾸지 말고 서식만 고치게 한다.
/// Gemma 4 E2B 실측: Python 판 지시문을 쓰면 제목을 지어 넣거나 줄을 빼고 문장을 고쳤다.
pub(crate) const LOCAL_SYSTEM: &str = "You clean up Markdown produced by a document converter. Fix only Markdown formatting: \
broken tables, list markers, heading levels, stray whitespace, broken line wraps. Do NOT add, remove, summarize, \
translate or reword any text. Keep every word, number and line of the original, in the same order. \
Do not add headings. Output only the Markdown, without code fences or comments.";

/// 한 번에 보내는 글자 수 기본값. 한글 Markdown 은 Gemma 토큰 하나에 약 1.5자이고
/// 답도 같은 길이라, 2500자면 문맥 4096 토큰(Ollama 기본)에도 들어간다.
const DEFAULT_CHUNK_CHARS: usize = 2500;

/// OpenAI 호환 chat/completions 호출. 긴 문서는 조각으로 나눠 보낸다.
pub fn polish_local(md: &str, model: &str, url: Option<&str>) -> (String, Option<String>) {
    let base = local_base(url);
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let mut client = LocalClient {
        url,
        base,
        model: model.to_string(),
        key: std::env::var("N2MD_LLM_API_KEY")
            .ok()
            .filter(|k| !k.is_empty()),
        no_think: true,
    };
    polish_chunks(md, "로컬 LLM", |c| client.polish_chunk(c))
}

/// 조각 글자 수 (`N2MD_LLM_CHUNK`, 기본 2500)
pub(crate) fn chunk_budget() -> usize {
    std::env::var("N2MD_LLM_CHUNK")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n >= 200)
        .unwrap_or(DEFAULT_CHUNK_CHARS)
}

/// 문서를 조각으로 나눠 `f` 로 다듬고 안전장치를 건다 (로컬 서버·내장 엔진 공통).
/// 표·그림 조각은 보내지 않는다. 낱말이 바뀌거나 링크가 빠진 조각은 원문을 쓴다.
/// `N2MD_LLM_STATS=1` 이면 보낸 조각·되돌린 조각 수를 stderr 로 낸다(실측용).
pub(crate) fn polish_chunks(
    md: &str,
    label: &str,
    mut f: impl FnMut(&str) -> Result<String, String>,
) -> (String, Option<String>) {
    let (body, images) = stash_images(md);
    let chunks = split_chunks(&body, chunk_budget());
    let mut out = Vec::with_capacity(chunks.len());
    let (mut sent, mut kept) = (0usize, 0usize);
    for (c, is_table) in &chunks {
        if *is_table || c.trim().is_empty() {
            out.push(c.clone());
            continue;
        }
        sent += 1;
        match f(c) {
            Ok(t) if same_words(c, &t) && same_links(c, &t) => out.push(t),
            Ok(_) => {
                kept += 1;
                out.push(c.clone());
            }
            // 첫 조각부터 실패하면 엔진·서버 문제로 보고 멈춘다
            Err(e) if sent == 1 => return (md.to_string(), Some(e)),
            Err(_) => {
                kept += 1;
                out.push(c.clone());
            }
        }
    }
    if std::env::var_os("N2MD_LLM_STATS").is_some() {
        eprintln!("llm-stats sent={sent} kept={kept}");
    }
    let text = restore_images(&out.join("\n\n"), &images);
    let warn =
        (kept > 0).then(|| format!("{label}: {sent}개 조각 중 {kept}개는 낱말이 바뀌어 원문을 씀"));
    (text, warn)
}

struct LocalClient {
    url: String,
    base: String,
    model: String,
    key: Option<String>,
    /// 생각 모드 끄기 요청을 보낼지. 서버가 거절하면 끈다.
    no_think: bool,
}

impl LocalClient {
    fn polish_chunk(&mut self, chunk: &str) -> Result<String, String> {
        loop {
            let mut body = json!({
                "model": self.model,
                "temperature": 0,
                "stream": false,
                "messages": [
                    { "role": "system", "content": LOCAL_SYSTEM },
                    { "role": "user", "content": chunk },
                ],
            });
            if self.no_think {
                // Gemma 4 는 생각 모드가 켜져 있으면 5~8배 느리다. 결과 품질은 같았다.
                // LM Studio·Ollama 는 reasoning_effort, llama-server 는 chat_template_kwargs 를 본다.
                body["reasoning_effort"] = json!("none");
                body["chat_template_kwargs"] = json!({ "enable_thinking": false });
            }
            let mut req = agent(600).post(&self.url);
            if let Some(k) = &self.key {
                req = req.header("Authorization", &format!("Bearer {k}"));
            }
            let mut resp = req.send_json(&body).map_err(|e| {
                format!(
                    "로컬 LLM 연결 실패 ({}): {} 에 서버가 떠 있는지 확인",
                    err_kind(&e),
                    self.base
                )
            })?;
            let status = resp.status().as_u16();
            let v: Value = resp
                .body_mut()
                .read_json()
                .map_err(|_| format!("로컬 LLM 다듬기 실패: HTTP {status}"))?;
            if status == 400 && self.no_think {
                // 모르는 필드를 거절하는 서버면 빼고 다시 보낸다
                self.no_think = false;
                continue;
            }
            if status != 200 {
                let msg = v["error"]["message"]
                    .as_str()
                    .or(v["error"].as_str())
                    .unwrap_or("")
                    .chars()
                    .take(200)
                    .collect::<String>();
                return Err(format!("로컬 LLM 다듬기 실패: HTTP {status} {msg}"));
            }
            let choice = &v["choices"][0];
            if choice["finish_reason"]
                .as_str()
                .is_some_and(|r| r != "stop")
            {
                return Err("로컬 LLM 답이 중간에 끊김".into());
            }
            let text = strip_fence(choice["message"]["content"].as_str().unwrap_or(""));
            if text.trim().is_empty() {
                return Err("로컬 LLM 결과가 비어 원문을 씀".into());
            }
            return Ok(text);
        }
    }
}

/// 낱말(글자·숫자 덩어리)이 원문과 똑같이 남았는지 본다. 서식만 고쳤다면 낱말은 그대로다.
/// 실측에서 모델이 제목 줄을 지우거나 머리행을 지어 넣는 일이 있어 길이 비교로는 모자랐다.
fn same_words(a: &str, b: &str) -> bool {
    fn words(s: &str) -> std::collections::HashMap<&str, usize> {
        let mut m = std::collections::HashMap::new();
        for w in s.split(|c: char| !c.is_alphanumeric()) {
            // <br> 은 서식이라 셈에서 뺀다
            if !w.is_empty() && w != "br" {
                *m.entry(w).or_insert(0) += 1;
            }
        }
        m
    }
    words(a) == words(b)
}

/// 원문의 링크 주소가 결과에 모두 남아 있는지 본다.
fn same_links(a: &str, b: &str) -> bool {
    a.split("](")
        .skip(1)
        .filter_map(|x| x.split(')').next())
        .all(|u| b.contains(u))
}

/// `(data:image/...;base64,...)` 는 모델에 보내지 않고 자리표로 바꿔 둔다.
fn stash_images(md: &str) -> (String, Vec<String>) {
    let mut out = String::with_capacity(md.len());
    let mut imgs = Vec::new();
    let mut rest = md;
    while let Some(p) = rest.find("](data:") {
        let after = &rest[p + 2..];
        let Some(end) = after.find(')') else { break };
        out.push_str(&rest[..p + 2]);
        out.push_str(&format!("n2md-img-{})", imgs.len()));
        imgs.push(after[..end].to_string());
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    (out, imgs)
}

fn restore_images(md: &str, imgs: &[String]) -> String {
    let mut s = md.to_string();
    for (i, data) in imgs.iter().enumerate().rev() {
        s = s.replace(&format!("](n2md-img-{i})"), &format!("]({data})"));
    }
    s
}

/// 빈 줄 단위 덩어리를 budget 글자 안으로 모은다. 코드 울타리는 가르지 않는다.
/// 표·그림 덩어리는 따로 떼어 `true` 로 표시하고 모델에 보내지 않는다
/// (그림 줄은 모델이 지운다).
/// (Gemma 4 E2B 실측: 복잡한 표에서 머리행을 지어 넣고 칸을 합치거나 숫자를 뺐다).
fn split_chunks(md: &str, budget: usize) -> Vec<(String, bool)> {
    let mut blocks: Vec<String> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    let mut in_fence = false;
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if line.trim().is_empty() && !in_fence {
            if !cur.is_empty() {
                blocks.push(cur.join("\n"));
                cur.clear();
            }
        } else {
            cur.push(line);
        }
    }
    if !cur.is_empty() {
        blocks.push(cur.join("\n"));
    }
    let len = |s: &str| s.chars().count();
    let mut chunks: Vec<(String, bool)> = Vec::new();
    let mut acc = String::new();
    for b in blocks {
        if b.lines().any(|l| {
            let t = l.trim_start();
            t.starts_with('|') || t.contains("![")
        }) {
            if !acc.is_empty() {
                chunks.push((std::mem::take(&mut acc), false));
            }
            chunks.push((b, true));
            continue;
        }
        if !acc.is_empty() && len(&acc) + len(&b) + 2 > budget {
            chunks.push((std::mem::take(&mut acc), false));
        }
        if !acc.is_empty() {
            acc.push_str("\n\n");
        }
        acc.push_str(&b);
    }
    if !acc.is_empty() {
        chunks.push((acc, false));
    }
    chunks
}

/// 모델이 결과 전체를 ```markdown 울타리로 감싸 돌려주면 벗긴다.
pub(crate) fn strip_fence(s: &str) -> String {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix("```")
        && let Some(body) = rest.strip_suffix("```")
    {
        let body = body
            .split_once('\n')
            .map(|(first, b)| {
                if first.trim().chars().all(char::is_alphanumeric) {
                    b
                } else {
                    body
                }
            })
            .unwrap_or(body);
        return body.trim_matches('\n').to_string() + "\n";
    }
    s.to_string()
}

fn polish_gemini(md: &str, model: &str) -> (String, Option<String>) {
    let Some(key) = std::env::var("GEMINI_API_KEY")
        .ok()
        .filter(|k| !k.is_empty())
    else {
        return (
            md.to_string(),
            Some("GEMINI_API_KEY 가 없어 다듬기를 건너뜀".into()),
        );
    };
    let model = if model.trim().is_empty() {
        DEFAULT_MODEL
    } else {
        model.trim()
    };
    let base = std::env::var("N2MD_GEMINI_BASE")
        .unwrap_or_else(|_| "https://generativelanguage.googleapis.com".into());
    let url = format!("{base}/v1beta/models/{model}:generateContent");
    let body = json!({ "contents": [ { "parts": [ { "text": prompt(md) } ] } ] });
    let resp = agent(600)
        .post(&url)
        .header("x-goog-api-key", &key)
        .send_json(&body);
    let mut resp = match resp {
        Ok(r) => r,
        // 오류 문구에 URL·키가 섞이지 않게 종류만 남긴다
        Err(e) => {
            return (
                md.to_string(),
                Some(format!("LLM 다듬기 실패: 연결 오류 ({})", err_kind(&e))),
            );
        }
    };
    let status = resp.status().as_u16();
    let v: Value = match resp.body_mut().read_json() {
        Ok(v) => v,
        Err(_) => {
            return (
                md.to_string(),
                Some(format!("LLM 다듬기 실패: HTTP {status}")),
            );
        }
    };
    if status != 200 {
        let msg = v["error"]["message"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(200)
            .collect::<String>();
        return (
            md.to_string(),
            Some(format!("LLM 다듬기 실패: HTTP {status} {msg}")),
        );
    }
    let text: String = v["candidates"][0]["content"]["parts"]
        .as_array()
        .map(|ps| ps.iter().filter_map(|p| p["text"].as_str()).collect())
        .unwrap_or_default();
    if text.trim().is_empty() {
        return (
            md.to_string(),
            Some("LLM 다듬기 결과가 비어 원문을 씀".into()),
        );
    }
    (text, None)
}

fn err_kind(e: &ureq::Error) -> &'static str {
    match e {
        ureq::Error::Timeout(_) => "시간 초과",
        ureq::Error::HostNotFound => "호스트 없음",
        ureq::Error::Io(_) => "입출력",
        ureq::Error::Tls(_) => "TLS",
        _ => "기타",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn preflight_reports_missing_engine() {
        // 비어 있는 포트: 잡았다가 놓은 포트를 쓴다
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", l.local_addr().unwrap());
        drop(l);
        let e = super::preflight("local", Some(&url)).unwrap();
        assert!(e.contains(&url), "{e}");
        assert!(super::preflight("/없는/모델.gguf", None).is_some());
    }

    #[test]
    fn preflight_accepts_any_http_answer() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let _ = s.read(&mut [0; 1024]);
            s.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        });
        assert_eq!(super::preflight("local", Some(&url)), None);
        h.join().unwrap();
    }

    #[test]
    fn chunks_skip_tables_and_keep_order() {
        let md = "# 제목\n\n문단 하나\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n둘\n\n셋";
        let c = super::split_chunks(md, 12);
        let tables: Vec<_> = c.iter().filter(|x| x.1).collect();
        assert_eq!(tables.len(), 1);
        assert!(tables[0].0.starts_with("| a | b |"));
        let joined: Vec<_> = c.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(joined.join("\n\n"), md);
        assert_eq!(super::split_chunks("가\n\n나", 10_000).len(), 1);
    }

    #[test]
    fn word_guard() {
        assert!(super::same_words("| 가 <br> 나 |", "| 가 나 |"));
        assert!(super::same_words("1. 첫째\n둘째", "1. 첫째\n* 둘째"));
        assert!(!super::same_words("Test Document\n\n본문", "본문"));
        assert!(!super::same_words("본문", "## 요약\n본문"));
    }

    #[test]
    fn images_roundtrip() {
        let md = "a ![](data:image/png;base64,AAA) b ![x](data:image/jpeg;base64,BBB)";
        let (s, imgs) = super::stash_images(md);
        assert!(!s.contains("base64"));
        assert_eq!(super::restore_images(&s, &imgs), md);
    }

    #[test]
    fn fence() {
        assert_eq!(
            super::strip_fence("```markdown\n# 제목\n본문\n```"),
            "# 제목\n본문\n"
        );
        assert_eq!(super::strip_fence("# 제목"), "# 제목");
    }
}
