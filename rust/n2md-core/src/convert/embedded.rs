//! 내장 LLM 엔진 (llama.cpp, `embedded-llm` 기능). 서버 없이 GGUF 모델 파일을 직접 돌린다.
//!
//! `--model embedded` 면 `N2MD_LLM_GGUF` 나 알려진 폴더에서 모델을 찾고,
//! `--model <경로>.gguf` 면 그 파일을 쓴다. 모델은 다듬는 동안만 올리고 끝나면 내린다.
//! 환경변수: `N2MD_LLM_THREADS`(CPU 스레드, 기본 논리 코어의 절반·최대 8), `N2MD_LLM_GPU_LAYERS`(GPU 에 올릴 층, 기본 Vulkan 판 전부·그 밖 0).

use std::path::{Path, PathBuf};

/// GGUF 파일을 찾는다. 이미지 입력용(mmproj) 파일은 뺀다.
pub fn find_model(spec: &str) -> Option<PathBuf> {
    if spec.to_ascii_lowercase().ends_with(".gguf") {
        let p = PathBuf::from(spec);
        return p.is_file().then_some(p);
    }
    if let Some(p) = std::env::var_os("N2MD_LLM_GGUF").map(PathBuf::from)
        && p.is_file()
    {
        return Some(p);
    }
    let mut roots = Vec::new();
    if let Some(d) = data_dir() {
        roots.push(d.join("models"));
    }
    if let Some(h) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        let h = PathBuf::from(h);
        roots.push(h.join(".cache/lm-studio/models"));
        roots.push(h.join(".lmstudio/models"));
    }
    let mut found = Vec::new();
    for r in roots {
        collect(&r, 0, &mut found);
    }
    // 실측 기준 추천 모델(Gemma 4 E2B Q3_K_M, 그다음 Q4_K_M)을 앞세운다
    let rank = |p: &Path| {
        let n = p.to_string_lossy().to_ascii_lowercase();
        (
            !n.contains("gemma-4-e2b"),
            !n.contains("q3_k_m"),
            !n.contains("q4_k_m"),
            n,
        )
    };
    found.sort_by_key(|p| rank(p));
    found.into_iter().next()
}

/// 내장 엔진용 모델 폴더 (`~/.local/share/n2md`, Windows `%LOCALAPPDATA%\n2md`)
pub fn data_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("n2md"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .map(|p| p.join("n2md"))
    }
}

fn collect(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() && depth < 3 {
            collect(&p, depth + 1, out);
        } else {
            let n = p.to_string_lossy().to_ascii_lowercase();
            if n.ends_with(".gguf") && !n.contains("mmproj") {
                out.push(p);
            }
        }
    }
}

#[cfg(not(feature = "embedded-llm"))]
pub fn polish(md: &str, _spec: &str) -> (String, Option<String>) {
    (
        md.to_string(),
        Some("이 빌드에는 내장 LLM 엔진이 없다 (embedded-llm 기능으로 빌드해야 한다)".into()),
    )
}

#[cfg(feature = "embedded-llm")]
pub fn polish(md: &str, spec: &str) -> (String, Option<String>) {
    let Some(path) = find_model(spec) else {
        return (
            md.to_string(),
            Some("내장 LLM: GGUF 모델 파일을 찾지 못함 (N2MD_LLM_GGUF 로 경로 지정)".into()),
        );
    };
    match engine::Engine::load(&path) {
        Ok(mut eng) => super::llm::polish_chunks(md, "내장 LLM", |c| eng.polish_chunk(c)),
        Err(e) => (md.to_string(), Some(format!("내장 LLM: {e}"))),
    }
}

#[cfg(feature = "embedded-llm")]
mod engine {
    use std::num::NonZeroU32;
    use std::path::Path;
    use std::sync::OnceLock;

    use llama_cpp_2::context::params::LlamaContextParams;
    use llama_cpp_2::llama_backend::LlamaBackend;
    use llama_cpp_2::llama_batch::LlamaBatch;
    use llama_cpp_2::model::params::LlamaModelParams;
    use llama_cpp_2::model::{LlamaChatMessage, LlamaModel};
    use llama_cpp_2::sampling::LlamaSampler;

    const N_CTX: u32 = 8192;

    fn backend() -> Result<&'static LlamaBackend, String> {
        static B: OnceLock<Result<LlamaBackend, String>> = OnceLock::new();
        B.get_or_init(|| {
            llama_cpp_2::send_logs_to_tracing(
                llama_cpp_2::LogOptions::default().with_logs_enabled(false),
            );
            LlamaBackend::init().map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
    }

    fn env_num(k: &str) -> Option<u32> {
        std::env::var(k).ok().and_then(|v| v.trim().parse().ok())
    }

    pub struct Engine {
        model: LlamaModel,
        threads: i32,
    }

    impl Engine {
        pub fn load(path: &Path) -> Result<Self, String> {
            let be = backend()?;
            let gpu = env_num("N2MD_LLM_GPU_LAYERS").unwrap_or(
                if cfg!(feature = "embedded-llm-vulkan") {
                    999
                } else {
                    0
                },
            );
            let params = LlamaModelParams::default().with_n_gpu_layers(gpu);
            let model = LlamaModel::load_from_file(be, path, &params)
                .map_err(|e| format!("모델을 읽지 못함 ({}): {e}", path.display()))?;
            let threads = env_num("N2MD_LLM_THREADS")
                .map(|n| n.max(1) as i32)
                // 논리 코어 전부(12)를 쓰면 하이퍼스레드끼리 다퉈 4스레드보다 수십 배 느렸다(실측).
                // 물리 코어 수에 가깝게 절반, 최대 8 로 둔다.
                .unwrap_or_else(|| {
                    std::thread::available_parallelism()
                        .map_or(4, |n| (n.get() as i32 / 2).clamp(1, 8))
                });
            Ok(Self { model, threads })
        }

        fn prompt(&self, chunk: &str) -> Result<String, String> {
            let msgs = vec![
                LlamaChatMessage::new("system".into(), super::super::llm::LOCAL_SYSTEM.into())
                    .map_err(|e| e.to_string())?,
                LlamaChatMessage::new("user".into(), chunk.into()).map_err(|e| e.to_string())?,
            ];
            let tmpl = self
                .model
                .chat_template(None)
                .map_err(|e| format!("대화 틀 없음: {e}"))?;
            let raw = tmpl.as_c_str().to_string_lossy();
            let mut p = match self.model.apply_chat_template(&tmpl, &msgs, true) {
                Ok(p) => p,
                // llama.cpp 내장 틀 목록에 아직 없는 Gemma 4 형식은 직접 만든다 (생각 모드 없음)
                Err(_) if raw.contains("<|turn>") => format!(
                    "<|turn>system\n{}<turn|>\n<|turn>user\n{chunk}<turn|>\n<|turn>model\n",
                    super::super::llm::LOCAL_SYSTEM
                ),
                Err(e) => return Err(format!("대화 틀 적용 실패: {e}")),
            };
            // Qwen3 처럼 생각 블록을 쓰는 모델은 빈 생각 블록을 미리 채워 생각 모드를 끈다
            if raw.contains("<think>") && !p.trim_end().ends_with("</think>") {
                p.push_str("<think>\n\n</think>\n\n");
            }
            Ok(p)
        }

        pub fn polish_chunk(&mut self, chunk: &str) -> Result<String, String> {
            let be = backend()?;
            let prompt = self.prompt(chunk)?;
            let ctx_params = LlamaContextParams::default()
                .with_n_ctx(NonZeroU32::new(N_CTX))
                .with_n_batch(N_CTX)
                .with_n_threads(self.threads)
                .with_n_threads_batch(self.threads);
            let mut ctx = self
                .model
                .new_context(be, ctx_params)
                .map_err(|e| format!("문맥을 만들지 못함: {e}"))?;
            let vocab = self.model.vocab();
            let tokens = vocab.tokenize(prompt.as_bytes(), true, true);
            let n_in = tokens.len();
            // 답은 원문보다 조금 길 수 있다
            let max_out = (n_in as u32 * 3 / 2 + 64).min(N_CTX.saturating_sub(n_in as u32));
            if max_out < 32 {
                return Err("조각이 문맥 길이를 넘음".into());
            }
            let mut batch = LlamaBatch::new(N_CTX as usize, 1);
            for (i, t) in tokens.iter().enumerate() {
                batch
                    .add(*t, i as i32, &[0], i + 1 == n_in)
                    .map_err(|e| e.to_string())?;
            }
            ctx.decode(&mut batch).map_err(|e| e.to_string())?;
            let mut sampler = LlamaSampler::greedy();
            let mut out = Vec::new();
            let mut ended = false;
            for pos in (n_in as i32..).take(max_out as usize) {
                let tok = sampler.sample(&ctx, batch.n_tokens() - 1);
                sampler.accept(tok);
                if vocab.is_eog(tok) {
                    ended = true;
                    break;
                }
                out.extend(vocab.token_to_piece(tok, false, None));
                batch.clear();
                batch.add(tok, pos, &[0], true).map_err(|e| e.to_string())?;
                ctx.decode(&mut batch).map_err(|e| e.to_string())?;
            }
            if !ended {
                return Err("내장 LLM 답이 중간에 끊김".into());
            }
            let mut text = String::from_utf8_lossy(&out).into_owned();
            // 생각 내용이 답에 섞여 나오면 뗀다
            for (open, close) in [("<|channel>", "<channel|>"), ("<think>", "</think>")] {
                if let (Some(a), Some(b)) = (text.find(open), text.find(close))
                    && a < b
                {
                    text.replace_range(a..b + close.len(), "");
                }
            }
            let text = super::super::llm::strip_fence(&text);
            if text.trim().is_empty() {
                return Err("내장 LLM 결과가 비어 원문을 씀".into());
            }
            Ok(text)
        }
    }
}
