//! LLM 다듬기 (Gemini). 키는 `GEMINI_API_KEY` 환경변수에서만 읽고 파일·로그에 남기지 않는다.
//! 실패하면 경고만 남기고 원문을 돌려준다 (Python 판 llm_polish 와 같음).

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

/// 다듬은 결과와 경고(있으면)를 돌려준다.
pub fn polish(md: &str, model: &str) -> (String, Option<String>) {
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
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(300)))
        .http_status_as_error(false)
        .build()
        .into();
    let resp = agent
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
