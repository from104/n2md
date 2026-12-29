//! LLM 다듬기. 내장 엔진(`embedded.rs`) 말고 세 백엔드를 둔다.
//!
//! - 로컬 (기본): OpenAI 호환 `/v1/chat/completions` (Ollama, llama.cpp `llama-server`, LM Studio 공통).
//!   주소 `N2MD_LLM_URL` (기본 `http://localhost:11434/v1`), 모델 `N2MD_LLM_MODEL` (기본 `gemma4:e2b`).
//!   모델은 앱에 넣지 않고 사용자가 띄운 서버를 쓴다.
//! - Gemini: `--model` 이 `gemini` 로 시작하면 쓴다. 키는 `GEMINI_API_KEY` 환경변수에서만 읽는다.
//! - OpenRouter: `--model` 이 `openrouter/` 로 시작하면 쓴다. 뒤는 OpenRouter 모델 ID 다.
//!   키는 `OPENROUTER_API_KEY` 환경변수에서만 읽고 OpenRouter 주소로만 보낸다.
//!
//! `--model local` 이면 `N2MD_LLM_MODEL` 을, 그 밖의 이름이면 그 이름을 로컬 서버 모델로 쓴다.
//! 키는 파일·로그에 남기지 않는다. 실패하면 경고만 남기고 원문을 돌려준다 (Python 판 llm_polish 와 같음).

use serde_json::{Value, json};

/// Gemini 기본 모델
pub const DEFAULT_MODEL: &str = "gemini-3.5-flash-lite";
/// 예전 기본 모델. Google 이 사용 중단으로 돌렸고, 설정에 남아 있으면 새 기본값으로 바꾼다.
pub const OLD_DEFAULT_MODEL: &str = "gemini-2.5-flash";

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

/// OpenRouter 모델을 고르는 `--model` 머리말. 로컬 서버 모델 이름에도 `/` 가 들어가 따로 둔다.
pub const OPENROUTER_PREFIX: &str = "openrouter/";
const OPENROUTER_URL: &str = "https://openrouter.ai/api/v1";

/// 화면에 내놓는 OpenRouter 모델
pub struct OpenRouterModel {
    pub label: &'static str,
    pub id: &'static str,
    /// 가장 낮은 생각 단계. 생각을 끌 수 없는 모델은 `none` 을 거절한다.
    effort: &'static str,
}

/// 가벼운 모델 목록. ID 와 생각 단계는 2026-12-29 `GET /api/v1/models` 에서 확인했다.
pub const OPENROUTER_MODELS: [OpenRouterModel; 5] = [
    OpenRouterModel {
        label: "Haiku",
        id: "anthropic/claude-haiku-5.5",
        effort: "none",
    },
    OpenRouterModel {
        label: "Luna",
        id: "openai/gpt-6-luna",
        effort: "none",
    },
    OpenRouterModel {
        label: "Helium",
        id: "google/gemini-helium",
        effort: "minimal",
    },
    OpenRouterModel {
        label: "GLM Flash",
        id: "z-ai/glm-5.3-flash",
        effort: "low",
    },
    OpenRouterModel {
        label: "DeepSeek Flash",
        id: "deepseek/deepseek-v4.1-flash",
        effort: "none",
    },
];

/// `openrouter/<ID>` 에서 ID 를 꺼낸다. ID 가 비면 목록의 첫 모델이다.
fn openrouter_id(model: &str) -> Option<&str> {
    let head = model.get(..OPENROUTER_PREFIX.len())?;
    if !head.eq_ignore_ascii_case(OPENROUTER_PREFIX) {
        return None;
    }
    let id = model[OPENROUTER_PREFIX.len()..].trim();
    Some(if id.is_empty() {
        OPENROUTER_MODELS[0].id
    } else {
        id
    })
}

/// 환경변수의 키. 비었으면 None.
fn env_key(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
}

/// 다듬은 결과와 경고(있으면)를 돌려준다.
/// `url` 은 로컬 서버 주소 (None 이면 `N2MD_LLM_URL` 또는 기본값).
pub fn polish(md: &str, model: &str, url: Option<&str>) -> (String, Option<String>) {
    let m = model.trim();
    if m.to_ascii_lowercase().starts_with("gemini") {
        polish_gemini(md, m)
    } else if let Some(id) = openrouter_id(m) {
        polish_openrouter(md, id)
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
    } else if openrouter_id(m).is_some() {
        env_key("OPENROUTER_API_KEY")
            .is_none()
            .then(|| "OPENROUTER_API_KEY 환경변수가 없다".into())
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

/// 로컬 소형 모델용 지시. 앞뒤 맥락을 보고 서식을 정리하되 낱말은 그대로 두게 한다.
/// Gemma 4 E2B 실측: 이웃 조각을 따로 붙여 보내면 그 내용까지 옮겨 써서 원문으로 되돌린 조각이 늘었다.
/// 그래서 맥락은 한 조각 안에서만 보게 한다.
pub(crate) const LOCAL_SYSTEM: &str = r#"You format Markdown produced by a document converter so that it is pleasant to read. Read the whole text first and use the surrounding context to decide what each line is, then format it:
- Mark an existing line that works as a section title as a heading. Use one outline for the whole text: the document title is #, parts such as "Ⅰ." or "제1장" are ##, numbered sections such as "1." below them are ###. Titles of the same kind always get the same level. Do not turn body text or list items into headings.
- Turn a run of parallel short items into a list with "- ", and indent sub-items under their parent.
- Join lines of one sentence that were broken in the middle. Separate paragraphs, headings and lists with one blank line.
- Keep a full-sentence paragraph as a paragraph, not a list item.
- A line such as [n2md-block-0] stands for a table or picture. Keep it on its own line, unchanged and in place.
- The text may start in the middle of a document. Then begin with its first line; do not make up a title.
- Leave text that already looks fine as it is.
Change formatting only. Do NOT add, remove, summarize, translate or reword any text. Keep every word and number in the same order. Copy numbering exactly: keep "Ⅰ.", "Ⅱ.", "①" and "1." as they are, never "I." or "II.". Never invent a heading or label that is not in the text. Output only the Markdown, without code fences or comments."#;

/// 한 번에 보내는 글자 수 기본값. 한글 Markdown 은 Gemma 토큰 하나에 약 1.5자이고
/// 답도 같은 길이라, 2500자면 문맥 4096 토큰(Ollama 기본)에도 들어간다.
const DEFAULT_CHUNK_CHARS: usize = 2500;

/// OpenAI 호환 chat/completions 호출. 긴 문서는 조각으로 나눠 보낸다.
pub fn polish_local(md: &str, model: &str, url: Option<&str>) -> (String, Option<String>) {
    let base = local_base(url);
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let mut client = ChatClient {
        service: Service::Local { base },
        url,
        model: model.to_string(),
        key: std::env::var("N2MD_LLM_API_KEY")
            .ok()
            .filter(|k| !k.is_empty()),
        no_think: true,
    };
    polish_chunks(md, "로컬 LLM", |c| client.polish_chunk(c))
}

/// OpenRouter 로 다듬는다. 로컬 서버와 같은 조각 나누기와 낱말·링크 검사를 거친다.
fn polish_openrouter(md: &str, id: &str) -> (String, Option<String>) {
    let Some(key) = env_key("OPENROUTER_API_KEY") else {
        return (
            md.to_string(),
            Some("OPENROUTER_API_KEY 가 없어 다듬기를 건너뜀".into()),
        );
    };
    let mut client = openrouter_client(OPENROUTER_URL, id, key);
    polish_chunks(md, "OpenRouter", |c| client.polish_chunk(c))
}

fn openrouter_client(base: &str, id: &str, key: String) -> ChatClient {
    let effort = OPENROUTER_MODELS
        .iter()
        .find(|m| m.id == id)
        .map_or("none", |m| m.effort);
    ChatClient {
        service: Service::OpenRouter { effort },
        url: format!("{base}/chat/completions"),
        model: id.to_string(),
        key: Some(key),
        no_think: true,
    }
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
/// 표·그림 덩어리는 자리표로 바꿔 보내고 제자리에 되돌린다. 낱말이나 그 순서가 바뀌거나
/// 링크가 빠진 조각은 원문을 쓴다.
/// `N2MD_LLM_STATS=1` 이면 보낸 조각·되돌린 조각 수를 stderr 로 낸다(실측용).
pub(crate) fn polish_chunks(
    md: &str,
    label: &str,
    mut f: impl FnMut(&str) -> Result<String, String>,
) -> (String, Option<String>) {
    let (body, images) = stash_images(md);
    let (body, blocks) = stash_blocks(&body);
    let chunks = split_chunks(&body, chunk_budget());
    let mut out = Vec::with_capacity(chunks.len());
    let (mut sent, mut kept) = (0usize, 0usize);
    // 답을 받지 못한 조각 수와 마지막 까닭
    let mut failed: (usize, String) = Default::default();
    for c in &chunks {
        let text = without_blocks(c);
        let original = || restore_blocks(c, c, &blocks).unwrap_or_else(|| c.clone());
        // 자리표뿐인 조각은 다듬을 글이 없다
        if text.trim().is_empty() {
            out.push(original());
            continue;
        }
        sent += 1;
        let polished = match f(c) {
            Ok(t) => {
                let t = drop_invented_headings(&text, &without_blocks(&t));
                let t = dedent_lists(&t);
                (same_words(&text, &t) && same_links(&text, &t))
                    .then(|| restore_blocks(&t, c, &blocks))
                    .flatten()
            }
            // 첫 조각부터 실패하면 엔진·서버 문제로 보고 멈춘다
            Err(e) if sent == 1 => return (md.to_string(), Some(e)),
            Err(e) => {
                failed = (failed.0 + 1, e);
                None
            }
        };
        out.push(polished.unwrap_or_else(|| {
            kept += 1;
            original()
        }));
    }
    if std::env::var_os("N2MD_LLM_STATS").is_some() {
        eprintln!("llm-stats sent={sent} kept={kept}");
    }
    let text = restore_images(&out.join("\n\n"), &images);
    let (failed, reason) = failed;
    let changed = kept - failed;
    let mut why = Vec::new();
    if changed > 0 {
        why.push(format!("{changed}개는 낱말이 바뀌어 원문을 씀"));
    }
    if failed > 0 {
        why.push(format!("{failed}개는 답을 받지 못해 원문을 씀 ({reason})"));
    }
    let warn = (kept > 0).then(|| format!("{label}: {sent}개 조각 중 {}", why.join(", ")));
    (text, warn)
}

enum Service {
    /// 사용자가 띄운 OpenAI 호환 서버
    Local { base: String },
    /// `effort`: 생각을 끄거나 가장 낮추는 값
    OpenRouter { effort: &'static str },
}

struct ChatClient {
    service: Service,
    url: String,
    model: String,
    key: Option<String>,
    /// 생각 모드 끄기 요청을 보낼지. 서버가 거절하면 끈다.
    no_think: bool,
}

impl ChatClient {
    fn label(&self) -> &'static str {
        match self.service {
            Service::Local { .. } => "로컬 LLM",
            Service::OpenRouter { .. } => "OpenRouter",
        }
    }

    fn polish_chunk(&mut self, chunk: &str) -> Result<String, String> {
        let label = self.label();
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
            match self.service {
                Service::Local { .. } if self.no_think => {
                    // Gemma 4 는 생각 모드가 켜져 있으면 5~8배 느리다. 결과 품질은 같았다.
                    // LM Studio·Ollama 는 reasoning_effort, llama-server 는 chat_template_kwargs 를 본다.
                    body["reasoning_effort"] = json!("none");
                    body["chat_template_kwargs"] = json!({ "enable_thinking": false });
                }
                Service::Local { .. } => {}
                Service::OpenRouter { effort } => {
                    // 보낸 글을 저장할 수 있는 제공자는 뺀다
                    body["provider"] = json!({ "data_collection": "deny" });
                    if self.no_think {
                        body["reasoning"] = json!({ "effort": effort });
                    }
                }
            }
            let mut req = agent(600).post(&self.url);
            if let Some(k) = &self.key {
                req = req.header("Authorization", &format!("Bearer {k}"));
            }
            let mut resp = req.send_json(&body).map_err(|e| match &self.service {
                Service::Local { base } => format!(
                    "로컬 LLM 연결 실패 ({}): {base} 에 서버가 떠 있는지 확인",
                    err_kind(&e)
                ),
                Service::OpenRouter { .. } => format!("OpenRouter 연결 실패 ({})", err_kind(&e)),
            })?;
            let status = resp.status().as_u16();
            let v: Value = resp
                .body_mut()
                .read_json()
                .map_err(|_| format!("{label} 다듬기 실패: HTTP {status}"))?;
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
                return Err(format!("{label} 다듬기 실패: HTTP {status} {msg}"));
            }
            let choice = &v["choices"][0];
            if choice["finish_reason"]
                .as_str()
                .is_some_and(|r| r != "stop")
            {
                return Err(format!("{label} 답이 중간에 끊김"));
            }
            let text = strip_fence(choice["message"]["content"].as_str().unwrap_or(""));
            if text.trim().is_empty() {
                return Err(format!("{label} 결과가 비어 원문을 씀"));
            }
            return Ok(text);
        }
    }
}

/// 낱말(글자·숫자 덩어리)이 원문과 같은 순서로 똑같이 남았는지 본다. 서식만 고쳤다면 낱말은 그대로다.
/// 실측에서 모델이 제목 줄을 지우거나 머리행을 지어 넣는 일이 있어 길이 비교로는 모자랐다.
fn same_words(a: &str, b: &str) -> bool {
    words(a).eq(words(b))
}

fn words(s: &str) -> impl Iterator<Item = &str> {
    // <br> 은 서식이라 셈에서 뺀다
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && *w != "br")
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

/// 빈 줄로 나뉜 덩어리. 코드 울타리는 가르지 않는다.
fn split_blocks(md: &str) -> Vec<String> {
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
    blocks
}

/// 표·그림 덩어리를 `[n2md-block-0]` 자리표로 바꾼다. 모델은 표 앞뒤 글을 이어서 보게 된다.
/// (Gemma 4 E2B 실측: 복잡한 표에서 머리행을 지어 넣고 칸을 합치거나 숫자를 뺐고, 그림 줄은 지웠다.)
fn stash_blocks(md: &str) -> (String, Vec<String>) {
    let mut stash = Vec::new();
    let body: Vec<String> = split_blocks(md)
        .into_iter()
        .map(|b| {
            let keep = b.lines().any(|l| {
                let t = l.trim_start();
                t.starts_with('|') || t.contains("![")
            });
            if keep {
                stash.push(b);
                format!("[n2md-block-{}]", stash.len() - 1)
            } else {
                b
            }
        })
        .collect();
    (body.join("\n\n"), stash)
}

/// 자리표만 있는 줄이면 그 번호. 모델이 붙인 목록·인용·강조 기호는 무시한다.
fn block_index(line: &str) -> Option<usize> {
    line.trim_matches(|c: char| !c.is_alphanumeric())
        .strip_prefix("n2md-block-")?
        .parse()
        .ok()
}

/// 원문 조각에서 자리표가 있던 곳을 앞선 낱말 수로 찾아, 다듬은 글의 같은 곳에 원래 덩어리를 넣는다.
/// 작은 모델은 자리표를 자주 빠뜨리므로 답에 남은 자리표는 믿지 않는다.
/// 넣을 곳이 줄 가운데면 `None`.
fn restore_blocks(md: &str, chunk: &str, blocks: &[String]) -> Option<String> {
    let mut places = Vec::new();
    let mut count = 0;
    for line in chunk.lines() {
        match block_index(line) {
            Some(i) => places.push((count, blocks.get(i)?.as_str())),
            None => count += words(line).count(),
        }
    }
    let mut places = places.into_iter().peekable();
    let mut out: Vec<&str> = Vec::new();
    let (mut count, mut in_fence, mut after_block) = (0, false, false);
    // 첫 줄 앞에도 넣을 수 있게 빈 줄 하나를 앞세운다
    for line in std::iter::once("").chain(md.lines().filter(|l| block_index(l).is_none())) {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if after_block && !line.trim().is_empty() {
            out.push("");
        }
        after_block = false;
        count += words(line).count();
        // 자리표를 빼면 그 앞뒤 빈 줄이 겹친다
        let doubled = line.trim().is_empty() && out.last().is_some_and(|l| l.trim().is_empty());
        if in_fence || !doubled {
            out.push(line);
        }
        while let Some((_, b)) = places.next_if(|p| p.0 == count && !in_fence) {
            if out.last().is_some_and(|l| !l.trim().is_empty()) {
                out.push("");
            }
            out.push(b);
            after_block = true;
        }
        if places.peek().is_some_and(|p| p.0 < count) {
            return None;
        }
    }
    places
        .next()
        .is_none()
        .then(|| out.join("\n").trim_matches('\n').to_string())
}

/// 모델이 지어 넣은 제목 줄을 뺀다. 원문의 다음 낱말과 이어지지 않는 제목 줄만 해당한다.
fn drop_invented_headings(original: &str, md: &str) -> String {
    let want: Vec<&str> = words(original).collect();
    let mut at = 0;
    let mut out = Vec::new();
    for line in md.lines() {
        let have: Vec<&str> = words(line).collect();
        if line.starts_with('#') && !want[at.min(want.len())..].starts_with(&have) {
            continue;
        }
        at += have.len();
        out.push(line);
    }
    out.join("\n")
}

/// 목록 항목이 아닌 줄 바로 아래에서 들여 쓴 목록을 왼쪽으로 당긴다.
/// 네 칸 들여 쓴 `- ` 는 문단의 이어진 줄로 읽혀 목록이 되지 않는다.
fn dedent_lists(md: &str) -> String {
    let is_item = |t: &str| {
        let rest = t.trim_start_matches(|c: char| c.is_ascii_digit());
        t.starts_with("- ")
            || t.starts_with("* ")
            || (rest.len() < t.len() && (rest.starts_with(". ") || rest.starts_with(") ")))
    };
    let mut out = Vec::new();
    let (mut shift, mut in_fence, mut under_list) = (0, false, false);
    for line in md.lines() {
        let t = line.trim_start_matches(' ');
        let indent = line.len() - t.len();
        let fence = t.starts_with("```");
        if in_fence || fence || t.is_empty() {
            in_fence ^= fence;
            out.push(line);
            continue;
        }
        if indent == 0 {
            shift = 0;
            under_list = is_item(t);
        } else if shift == 0 && !under_list && is_item(t) {
            shift = indent;
        }
        out.push(&line[shift.min(indent)..]);
    }
    out.join("\n")
}

/// 자리표 줄을 뺀 글
fn without_blocks(md: &str) -> String {
    md.lines()
        .filter(|l| block_index(l).is_none())
        .collect::<Vec<_>>()
        .join("\n")
}

/// 빈 줄 단위 덩어리를 budget 글자 안으로 모은다.
fn split_chunks(md: &str, budget: usize) -> Vec<String> {
    let len = |s: &str| s.chars().count();
    let mut chunks: Vec<String> = Vec::new();
    let mut acc = String::new();
    for b in split_blocks(md) {
        if !acc.is_empty() && len(&acc) + len(&b) + 2 > budget {
            chunks.push(std::mem::take(&mut acc));
        }
        if !acc.is_empty() {
            acc.push_str("\n\n");
        }
        acc.push_str(&b);
    }
    if !acc.is_empty() {
        chunks.push(acc);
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

    /// 요청을 차례로 받아 정해 둔 답을 주고, 받은 요청(머리줄과 본문)을 돌려주는 서버
    fn mock(
        answers: Vec<(u16, serde_json::Value)>,
    ) -> (
        String,
        std::thread::JoinHandle<Vec<(String, serde_json::Value)>>,
    ) {
        use std::io::{BufRead, BufReader, Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/api/v1", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for (status, answer) in answers {
                let (s, _) = l.accept().unwrap();
                let mut r = BufReader::new(s);
                let (mut head, mut len) = (String::new(), 0);
                loop {
                    let mut line = String::new();
                    r.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                    let lower = line.to_ascii_lowercase();
                    if let Some(n) = lower.strip_prefix("content-length:") {
                        len = n.trim().parse().unwrap();
                    }
                    head += &line;
                }
                let mut body = vec![0; len];
                r.read_exact(&mut body).unwrap();
                seen.push((head, serde_json::from_slice(&body).unwrap()));
                let a = answer.to_string();
                write!(
                    r.get_mut(),
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{a}",
                    a.len()
                )
                .unwrap();
            }
            seen
        });
        (base, h)
    }

    fn answer(text: &str) -> (u16, serde_json::Value) {
        let v = serde_json::json!({
            "choices": [{ "finish_reason": "stop", "message": { "content": text } }]
        });
        (200, v)
    }

    #[test]
    fn openrouter_names() {
        use super::openrouter_id;
        assert_eq!(
            openrouter_id("openrouter/z-ai/glm-5.3-flash"),
            Some("z-ai/glm-5.3-flash")
        );
        assert_eq!(
            openrouter_id("openrouter/"),
            Some(super::OPENROUTER_MODELS[0].id)
        );
        assert_eq!(openrouter_id("google/gemma-4-e2b"), None);
        assert_eq!(openrouter_id("가나다라마바사"), None);
    }

    #[test]
    fn openrouter_request_and_word_guard() {
        let (base, h) = mock(vec![answer("# 제목\n\n본문 글"), answer("다른 글")]);
        let id = "z-ai/glm-5.3-flash";
        let mut c = super::openrouter_client(&base, id, "test-key".into());
        let mut polish = |md| super::polish_chunks(md, "OpenRouter", |t| c.polish_chunk(t));
        let (ok, warn) = polish("제목\n\n본문 글");
        assert!(ok.starts_with("# 제목"), "{ok}");
        assert_eq!(warn, None);
        // 낱말이 바뀐 답은 쓰지 않는다
        let (kept, warn) = polish("제목\n\n본문 글");
        assert_eq!(kept.trim(), "제목\n\n본문 글");
        assert!(warn.unwrap().contains("낱말이 바뀌어"));

        let seen = h.join().unwrap();
        let (head, body) = &seen[0];
        assert!(head.starts_with("POST /api/v1/chat/completions "), "{head}");
        assert!(
            head.to_ascii_lowercase()
                .contains("authorization: bearer test-key")
        );
        assert_eq!(body["model"], id);
        assert_eq!(body["reasoning"]["effort"], "low");
        assert_eq!(body["provider"]["data_collection"], "deny");
        assert!(body.get("chat_template_kwargs").is_none());
    }

    #[test]
    fn openrouter_drops_reasoning_when_refused() {
        let refused = serde_json::json!({ "error": { "message": "Reasoning is mandatory" } });
        let (base, h) = mock(vec![(400, refused), answer("글")]);
        let mut c = super::openrouter_client(&base, "some/other-model", "k".into());
        assert_eq!(c.polish_chunk("글").unwrap(), "글");
        let seen = h.join().unwrap();
        assert_eq!(seen[0].1["reasoning"]["effort"], "none");
        assert!(seen[1].1.get("reasoning").is_none());
        assert_eq!(seen[1].1["provider"]["data_collection"], "deny");
    }

    #[test]
    fn failed_chunk_reports_reason() {
        let md = format!("{}\n\n{}", "가 ".repeat(1500), "나 ".repeat(1500));
        let mut n = 0;
        let (out, warn) = super::polish_chunks(&md, "OpenRouter", |c| {
            n += 1;
            if n == 1 {
                Ok(c.into())
            } else {
                Err("HTTP 402".into())
            }
        });
        assert!(out.contains('나'));
        let warn = warn.unwrap();
        assert!(
            warn.contains("HTTP 402") && !warn.contains("낱말이"),
            "{warn}"
        );
    }

    #[test]
    fn chunks_keep_order() {
        let md = "# 제목\n\n문단 하나\n\n둘\n\n셋";
        assert_eq!(super::split_chunks(md, 12).join("\n\n"), md);
        assert!(super::split_chunks(md, 12).len() > 1);
        assert_eq!(super::split_chunks("가\n\n나", 10_000).len(), 1);
    }

    const WITH_TABLE: &str =
        "제목\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n가\n나\n\n![그림](x.png)";

    /// 모델이 자리표를 지워도 표와 그림은 제자리에 돌아온다
    #[test]
    fn blocks_return_to_place() {
        let want = "# 제목\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n- 가\n- 나\n\n![그림](x.png)";
        for answer in [
            "# 제목\n\n- 가\n- 나",
            "# 제목\n\n- 가\n- 나\n\n[n2md-block-0]\n\n[n2md-block-1]",
        ] {
            let (t, w) = super::polish_chunks(WITH_TABLE, "시험", |c| {
                assert!(!c.contains('|') && c.contains("[n2md-block-0]"));
                Ok(answer.into())
            });
            assert_eq!(t, want);
            assert!(w.is_none());
        }
    }

    /// 낱말 순서가 바뀌거나 표 자리가 줄 가운데가 되면 원문을 쓴다
    #[test]
    fn unsafe_answers_keep_original() {
        for answer in ["# 제목\n\n- 나\n- 가", "제목 가 나"] {
            let (t, w) = super::polish_chunks(WITH_TABLE, "시험", |_| Ok(answer.into()));
            assert_eq!(t, WITH_TABLE);
            assert!(w.is_some());
        }
    }

    #[test]
    fn invented_heading_is_dropped() {
        let (t, w) =
            super::polish_chunks("가\n나", "시험", |_| Ok("# 요약\n\n- 가\n- 나".into()));
        assert_eq!(t.trim(), "- 가\n- 나");
        assert!(w.is_none());
    }

    #[test]
    fn list_under_paragraph_is_dedented() {
        let f = super::dedent_lists;
        assert_eq!(
            f("준비물\n    - 가\n        - 나\n    - 다"),
            "준비물\n- 가\n    - 나\n- 다"
        );
        let nested = "1. 모집\n    - 가\n    - 나";
        assert_eq!(f(nested), nested);
        let code = "글\n```\n    - 가\n```";
        assert_eq!(f(code), code);
    }

    #[test]
    fn table_after_code_stays_outside_fence() {
        let md = "```\nlet x\n```\n\n| a |\n| --- |";
        let (t, _) = super::polish_chunks(md, "시험", |c| Ok(c.into()));
        assert_eq!(t, md);
    }

    #[test]
    fn word_guard() {
        assert!(super::same_words("| 가 <br> 나 |", "| 가 나 |"));
        assert!(super::same_words("1. 첫째\n둘째", "1. 첫째\n* 둘째"));
        assert!(!super::same_words("Test Document\n\n본문", "본문"));
        assert!(!super::same_words("본문", "## 요약\n본문"));
        assert!(!super::same_words("가 나", "나 가"));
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
