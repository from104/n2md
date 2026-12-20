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
pub fn polish(md: &str, model: &str) -> (String, Option<String>) {
    let m = model.trim();
    if m.to_ascii_lowercase().starts_with("gemini") {
        polish_gemini(md, m)
    } else {
        let name = if m.is_empty() || m.eq_ignore_ascii_case("local") {
            std::env::var("N2MD_LLM_MODEL")
                .ok()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_LOCAL_MODEL.into())
        } else {
            m.to_string()
        };
        polish_local(md, &name)
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(600)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// OpenAI 호환 chat/completions 호출
pub fn polish_local(md: &str, model: &str) -> (String, Option<String>) {
    let base = std::env::var("N2MD_LLM_URL").unwrap_or_else(|_| DEFAULT_LOCAL_URL.into());
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let body = json!({
        "model": model,
        "temperature": 0.2,
        "stream": false,
        "messages": [ { "role": "user", "content": prompt(md) } ],
    });
    let mut req = agent().post(&url);
    // llama-server --api-key 등 키가 필요한 서버용 (선택)
    let key = std::env::var("N2MD_LLM_API_KEY")
        .ok()
        .filter(|k| !k.is_empty());
    if let Some(k) = &key {
        req = req.header("Authorization", &format!("Bearer {k}"));
    }
    let mut resp = match req.send_json(&body) {
        Ok(r) => r,
        Err(e) => {
            return (
                md.to_string(),
                Some(format!(
                    "로컬 LLM 연결 실패 ({}): {base} 에 서버가 떠 있는지 확인",
                    err_kind(&e)
                )),
            );
        }
    };
    let status = resp.status().as_u16();
    let v: Value = match resp.body_mut().read_json() {
        Ok(v) => v,
        Err(_) => {
            return (
                md.to_string(),
                Some(format!("로컬 LLM 다듬기 실패: HTTP {status}")),
            );
        }
    };
    if status != 200 {
        let msg = v["error"]["message"]
            .as_str()
            .or(v["error"].as_str())
            .unwrap_or("")
            .chars()
            .take(200)
            .collect::<String>();
        return (
            md.to_string(),
            Some(format!("로컬 LLM 다듬기 실패: HTTP {status} {msg}")),
        );
    }
    let text = v["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .to_string();
    let text = strip_fence(&text);
    if text.trim().is_empty() {
        return (
            md.to_string(),
            Some("로컬 LLM 결과가 비어 원문을 씀".into()),
        );
    }
    (text, None)
}

/// 모델이 결과 전체를 ```markdown 울타리로 감싸 돌려주면 벗긴다.
fn strip_fence(s: &str) -> String {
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
    let resp = agent()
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
    fn fence() {
        assert_eq!(
            super::strip_fence("```markdown\n# 제목\n본문\n```"),
            "# 제목\n본문\n"
        );
        assert_eq!(super::strip_fence("# 제목"), "# 제목");
    }
}
