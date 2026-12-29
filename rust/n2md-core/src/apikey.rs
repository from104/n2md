//! API 키 보관. 화면에서 넣은 키는 운영체제 보안 저장소(Windows 자격 증명 관리자,
//! Linux Secret Service)에 둔다. 설정 파일·로그·오류 문구에는 쓰지 않는다.
//!
//! 저장소는 잠금 해제 창을 띄우며 기다릴 수 있으므로 화면 스레드에서 부르지 않는다.

use std::sync::Mutex;

const SERVICE: &str = "n2md";

/// 지금 쓰는 키가 어디서 왔는지
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySource {
    /// 없음
    Missing,
    /// 보안 저장소
    Saved,
    /// 저장하지 못해 이번 실행에만 씀
    Session,
    /// 환경변수
    Env,
}

pub struct ApiKey {
    /// 저장소 안의 항목 이름
    name: &'static str,
    env: &'static str,
    /// 저장소에서 읽었거나 이번에 넣은 키. 문서마다 저장소를 다시 열지 않게 한다.
    cache: Mutex<Option<(String, KeySource)>>,
}

/// OpenRouter 키
pub static OPENROUTER: ApiKey = ApiKey::new("openrouter-api-key", "OPENROUTER_API_KEY");

impl ApiKey {
    const fn new(name: &'static str, env: &'static str) -> Self {
        Self {
            name,
            env,
            cache: Mutex::new(None),
        }
    }

    fn entry(&self) -> keyring::Result<keyring::Entry> {
        keyring::Entry::new(SERVICE, self.name)
    }

    /// 키와 그 출처. 화면에서 저장한 키가 먼저고, 없으면 환경변수를 본다.
    fn find(&self) -> Option<(String, KeySource)> {
        let mut cache = self.cache.lock().unwrap();
        if cache.is_none() {
            *cache = self
                .entry()
                .and_then(|e| e.get_password())
                .ok()
                .and_then(|k| check(&k).ok().map(|k| (k, KeySource::Saved)));
        }
        cache.clone().or_else(|| {
            let k = check(&std::env::var(self.env).ok()?).ok()?;
            Some((k, KeySource::Env))
        })
    }

    pub fn get(&self) -> Option<String> {
        self.find().map(|(k, _)| k)
    }

    pub fn source(&self) -> KeySource {
        self.find().map_or(KeySource::Missing, |(_, s)| s)
    }

    /// 키를 저장한다. 저장소를 쓸 수 없으면 이번 실행에만 쓰고 `Session` 을 돌려준다.
    pub fn save(&self, key: &str) -> Result<KeySource, &'static str> {
        let key = check(key)?;
        let saved = self.entry().and_then(|e| e.set_password(&key));
        let source = match saved {
            Ok(()) => KeySource::Saved,
            Err(_) => KeySource::Session,
        };
        *self.cache.lock().unwrap() = Some((key, source));
        Ok(source)
    }

    /// 저장한 키를 지운다. 환경변수는 그대로다.
    pub fn delete(&self) -> Result<(), &'static str> {
        let was = self.cache.lock().unwrap().take();
        match self.entry().and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            // 저장소 없이 이번 실행에만 쓰던 키는 위에서 이미 버렸다
            Err(_) if was.is_some_and(|(_, s)| s == KeySource::Session) => Ok(()),
            Err(_) => Err("보안 저장소를 열지 못해 키를 지우지 못함"),
        }
    }
}

/// 앞뒤 공백을 떼고 HTTP 머리줄에 넣을 수 있는 글자만 있는지 본다.
fn check(key: &str) -> Result<String, &'static str> {
    let key = key.trim();
    if key.is_empty() {
        Err("키가 비어 있음")
    } else if !key.bytes().all(|b| b.is_ascii_graphic()) {
        Err("키에 쓸 수 없는 글자가 있음")
    } else {
        Ok(key.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_text_is_checked() {
        assert_eq!(check(" test-key\n"), Ok("test-key".into()));
        assert!(check("  ").is_err());
        assert!(check("a\r\nX: b").is_err());
        assert!(check("한글").is_err());
    }

    /// 실제 보안 저장소를 쓴다. `cargo test -p n2md-core -- --ignored key_store`
    #[test]
    #[ignore]
    fn key_store_roundtrip() {
        const NAME: &str = "n2md-self-test";
        const NO_ENV: &str = "N2MD_SELF_TEST_UNSET";
        let a = ApiKey::new(NAME, NO_ENV);
        assert_eq!(a.save("dummy-value"), Ok(KeySource::Saved));
        // 캐시가 없는 새 값으로 읽어 저장소에 들어갔는지 본다
        let b = ApiKey::new(NAME, NO_ENV);
        assert_eq!(b.get().as_deref(), Some("dummy-value"));
        assert_eq!(b.source(), KeySource::Saved);
        b.delete().unwrap();
        assert_eq!(ApiKey::new(NAME, NO_ENV).source(), KeySource::Missing);
    }
}
