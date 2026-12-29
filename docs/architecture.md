# 아키텍처

Rust 워크스페이스 `rust/` 는 크레이트 세 개로 나뉜다.

| 크레이트 | 바이너리 | 내용 |
|---|---|---|
| `n2md-core` | (라이브러리) | 변환기, 확장자 매핑, 저장 위치 처리, LLM 다듬기, 내장 엔진, 모델 받기, API 키 보관 |
| `n2md-gui` | `n2md-gui` | Slint GUI. `src/main.rs`(상태·이벤트), `ui/app.slint`(화면) |
| `n2md-cli` | `n2md` | clap CLI. `convert`, `model-download` |

GUI 와 CLI 는 변환 로직을 갖지 않고 `n2md-core` 만 부른다.

## n2md-core

### 변환기

```rust
pub trait Converter: Send + Sync {
    fn name(&self) -> &str;
    fn convert(&self, input: &str, opts: &ConvertOptions) -> Result<String>;
}
```

- `get_converter(ext)`: 소문자 확장자(`.pdf` 등)를 정적 변환기에 잇는다. URL 은 `is_url` 로 가려 HTML 변환기로 보낸다.
- `convert_file(input, output_dir, base_input_dir, keep_tree, opts)`: 변환하고 `<이름>.md` 로 저장한 뒤 저장한 경로를 돌려준다. 폴더 일괄 변환은 `base_input_dir`·`keep_tree` 로 하위 폴더 구조를 따라 저장한다. 같은 이름이 있으면 `unique_path` 가 `<이름> (1).md` 를 고른다(GUI 경로). CLI 는 출력 파일을 그대로 쓴다.
- `collect_files(dir, exts, recursive)`: 폴더 일괄 변환용 파일 목록. 확장자 비교는 대소문자를 가리지 않는다.
- `SUPPORTED_EXTENSIONS`: GUI 의 파일 고르기 필터와 폴더 일괄 확장자 목록. `.txt`·`.tiff`·`.bmp` 는 여기에 없고 `get_converter` 만 안다. CLI 와 GUI 단일 파일(끌어 놓기, "모든 파일")에서 변환된다.
- `ConvertOptions { model, llm_url, warnings }`: `model` 이 있으면 변환 뒤 다듬는다. `warnings` 를 주면 경고를 거기에 모으고(GUI 로그), 없으면 stderr 로 낸다(CLI).

`convert/` 아래 모듈:

| 모듈 | 형식 | 구현 |
|---|---|---|
| `hwp.rs` | `.hwp` `.hwpx` | rhwp 0.9.2 의 쪽별 Markdown 을 합치고 쪽마다 되풀이되는 표·쪽 번호·그림 자리표를 지운다. rhwp 가 못 읽는 단순 HWPX 는 `Contents/section*.xml` 의 글자만 뽑는다 |
| `markitdown.rs` | `.docx` `.pptx` `.xlsx` `.xls` `.csv` `.epub` `.html` `.htm` `.txt`, URL | markitdown-core 0.2.4. 시트 칸의 `NaN`·`120.0` 을 빈 칸·`120` 으로 고친다 |
| `odt.rs` | `.odt` | `content.xml` 의 제목·문단·목록·표 (zip, quick-xml) |
| `rtf.rs` | `.rtf` | striprtf 방식, `\ansicpg`·`\uN` 처리 (encoding_rs) |
| `pdf.rs` | `.pdf` | unpdf 0.57.1. 쪽당 글자 20자 미만이면 300dpi 로 그려 OCR. 2열 표로 잘못 잡힌 글머리표 목록을 목록으로 되돌린다. 64px 이상 그림을 `<이름>_images/<파일명>-<쪽-1>-<번호>.png` 로 저장 |
| `ocr.rs` | 이미지, 스캔 PDF | 시스템 `tesseract` 실행 파일 호출. 언어는 `N2MD_OCR_LANG`, 없으면 `kor+eng` 중 설치된 것. 한국어 언어팩이 없으면 결과 앞에 안내를 붙인다 |
| `llm.rs` | (후처리) | 다듬기 백엔드 고르기, 조각 나누기, 결과 검사 |
| `embedded.rs` | (후처리) | 내장 llama.cpp 엔진, 모델 찾기, 모델 받기 |

OCR 은 libtesseract 링크(leptess) 대신 실행 파일을 부른다. leptess 는 Windows 에서 tesseract·leptonica DLL 을 함께 빌드·배포해야 한다. 실행 파일 호출은 사용자가 UB Mannheim 설치판만 깔면 되고 없어도 앱이 뜬다.

### Python 브리지 (`python.rs`)

기본 경로에서는 쓰지 않는다. `N2MD_PY_FALLBACK=1` 이면 Rust 변환이 실패한 파일만 `main.py` 로 다시 변환한다. `N2MD_PYTHON`(실행 파일)과 `N2MD_PY_ROOT`(`main.py` 위치)로 지정하고 없으면 저장소의 `venv`·`.venv`·`python3`·`python` 중 `import typer, converters` 가 되는 첫 번째를 쓴다.

### LLM 다듬기 (`llm.rs`)

`polish(md, model, url)` 이 모델 이름으로 백엔드를 고른다.

| 모델 값 | 백엔드 |
|---|---|
| `gemini*` | Gemini REST. 표·그림을 포함한 문서를 통째로 보내고 답을 검사 없이 쓴다. 지시문도 다르다(`prompt`). 키는 `GEMINI_API_KEY` |
| `openrouter/<ID>` | OpenRouter `/chat/completions`. 키는 `apikey.rs` 가 보안 저장소, `OPENROUTER_API_KEY` 순으로 찾음. 생각은 모델이 받는 가장 낮은 단계로 보내고, 400 이면 빼고 다시 보낸다 |
| `embedded`, `*.gguf` | `embedded::polish` |
| 그 밖(`local`, 빈 값 포함) | OpenAI 호환 `/v1/chat/completions`. `local`·빈 값이면 `N2MD_LLM_MODEL` |

로컬 서버, OpenRouter, 내장 엔진은 `polish_chunks` 를 함께 쓴다. 낱말·링크 검사는 여기에 있으므로 Gemini 에는 적용되지 않는다.

1. 그림 데이터 URL(`](data:...)`)을 `](n2md-img-N)` 로 바꿔 둔다.
2. 문서를 `N2MD_LLM_CHUNK`(2500자) 안팎으로 나눈다. 코드 울타리 안에서는 자르지 않는다. 표 줄(`|` 로 시작)과 그림이 있는 덩어리는 보내지 않고 `[n2md-block-N]` 자리표만 남겨 앞뒤 글이 이어지게 한다.
3. 조각마다 시스템 지시(조각 전체의 앞뒤 맥락을 보고 제목·목록·문단을 정리하되 낱말은 그대로, 없는 제목 추가 금지)와 온도 0 으로 부른다. 생각 모드는 `reasoning_effort: none`, `chat_template_kwargs.enable_thinking: false` 로 끄고 서버가 400 을 주면 빼고 다시 보낸다.
4. 지어 넣은 제목 줄은 뺀다. 결과의 낱말(`<br>` 제외)이 원문과 같은 순서로 같고 링크가 모두 남아 있을 때만 받아들인다. 표·그림은 앞선 낱말 수로 자리를 찾아 되돌린다. 아니면 원문 조각을 쓰고 경고 수를 센다.
5. 첫 조각부터 실패하면(서버 없음 등) 원문을 돌려주고 경고를 낸다.

`preflight(model, url)` 은 변환 전에 엔진을 쓸 수 있는지(모델 파일, 서버 응답, API 키) 본다. GUI 는 변환을 누를 때 작업 스레드에서 부르고, 쓸 수 없으면 변환하지 않고 옵션 카드에 까닭을 보인다. CLI 는 부르지 않고 변환 뒤 경고만 낸다.

`N2MD_LLM_STATS=1` 이면 `llm-stats sent=N kept=K` 를 stderr 로 찍는다(비교·측정용).

### 내장 엔진 (`embedded.rs`, 기능 `embedded-llm`)

- llama-cpp-2 0.1.161(`default-features = false`, OpenMP 없음). `embedded-llm-vulkan` 은 `llama-cpp-2/vulkan` 을 더 켠다.
- 모델 찾기: `.gguf` 경로가 주어지면 그 파일, 아니면 `N2MD_LLM_GGUF`, `data_dir()/models`, LM Studio 폴더 두 곳을 깊이 3까지 뒤진다. `mmproj` 는 뺀다. gemma-4-e2b, q3_k_m, q4_k_m 순으로 먼저 고른다.
- 백엔드는 처음 한 번 만들고 로그를 끈다. 조각마다 새 문맥(8192 토큰)을 만들고 탐욕 표집으로 입력 길이의 1.5배+64 토큰까지 생성한다.
- 스레드: `N2MD_LLM_THREADS`, 기본 논리 코어의 절반(1~8). 논리 코어를 모두 쓰면 하이퍼스레딩 CPU 에서 수십 배 느려졌다.
- GPU 층: `N2MD_LLM_GPU_LAYERS`, Vulkan 판 기본 999. 찾은 GPU 가 모두 내장 그래픽이면 0(UHD 630 에서 `N2MD_LLM_GPU_LAYERS` 로 비교해 CPU 가 빨랐다, `building.md`). Vulkan 장치가 없으면 llama.cpp 가 CPU 로 돈다.
- 대화 틀: Gemma 4 는 llama.cpp 내장 틀 목록에 없어 `<|turn>system … <turn|>` 형식을 직접 만든다. 생각 블록 틀(Qwen3 등)은 빈 생각 블록을 붙여 끈다. 출력의 `<|channel>…<channel|>`, `<think>…</think>`, 코드 울타리는 지운다.
- 기능 없이 빌드하면 `polish` 는 원문과 "내장 엔진 없음" 경고를 돌려준다.

### 모델 받기 (`embedded.rs`)

- `DEFAULT_MODEL`: 파일 이름, URL, 크기, sha256, 라이선스 링크를 담은 상수.
- `download_model(spec, progress)`: `models_dir()` 에 `.part` 로 받는다. 남은 공간(필요량+256MB)을 먼저 본다. `.part` 가 있으면 `Range` 로 이어받고 서버가 200 을 주면 처음부터 쓴다. `progress` 가 `false` 를 돌려주면 멈추고 `.part` 를 남긴다. 다 받으면 sha256 을 맞춰 보고 다르면 지운다. 맞으면 이름을 바꾼다.
- `existing_model(spec)`: 이름·크기가 같은 파일이 받는 곳이나 LM Studio 폴더에 있으면 그 경로.
- `free_space`: Unix `statvfs`, Windows `GetDiskFreeSpaceExW`.

### API 키 보관 (`apikey.rs`)

- keyring 크레이트로 Windows 자격 증명 관리자와 Linux Secret Service 에 둔다. 서비스 이름 `n2md`, 항목 `openrouter-api-key`.
- 읽는 순서는 저장소, `OPENROUTER_API_KEY`. 저장소를 쓸 수 없으면 프로세스 메모리에만 두고 `KeySource::Session` 을 돌려준다.
- 저장소가 잠금 해제 창을 띄우며 기다릴 수 있어 화면 스레드에서 부르지 않는다.
- 설정 파일·로그·오류 문구에 키를 쓰지 않는다. Gemini 키는 환경변수로만 받는다.

## n2md-gui

- `ui/app.slint`: 머리줄(앱 아이콘, 단일 파일·폴더 일괄 세그먼트, 테마·정보 단추), `FileArea`(빈 목록은 끌어 놓기 영역), `OptionsCard`(저장 위치·LLM 다듬기·확장자·하위 폴더 설정 행, LLM 을 켜면 엔진 설정 행이 펼쳐진다), 아래 동작줄, 로그 서랍, 확장자 고르기 팝업. 색·모서리는 `Theme` 전역(UNIM 디자인 토큰), 규칙은 `docs/design/system/README.md`.
- `src/main.rs`: 목록 모델(`VecModel`)을 스레드 지역 `State` 에 두고 작업 스레드는 `Poster` 로 `Msg` 를 보내 `slint::invoke_from_event_loop` 에서 화면을 고친다. 변환·모델 받기 모두 이 방식이다.
- 변환 대상: `Scope`(`Auto` 대기 항목, 없으면 전체 · `All` 전체 · `One` 한 줄). 다듬기 엔진이 없어 보류한 대상은 `State.held` 에 두고 "다듬지 않고 변환"이 이어받는다.
- 설정: `settings.json` 에 LLM 카드 값만 저장한다. 변환을 시작할 때와 창을 닫을 때 쓴다. API 키는 넣지 않는다. 0.2.0 이 저장한 옛 기본값(로컬 서버, `gemini-2.5-flash`)은 읽을 때 새 기본값으로 바꾼다.
- 완료 문구: `done_status` 가 성공 수와 경고 수를 낸다. 경고는 `ConvertOptions.warnings` 에 모아 로그로 보낸다.
- 결과 열기: 줄마다 저장한 경로를 절대 경로로 들고 있다가 시스템 기본 앱으로 연다.
- 글꼴: Linux 는 `prefer_korean_font` 가 설치된 한글 글꼴을 기본 글꼴 맨 앞에 둔다. 자모만 있는 글꼴이 먼저 뽑히면 받침 없는 글자가 풀려 보인다.
- 끌어 놓기: `slint::winit_030::WinitWindowAccessor::on_winit_window_event` 로 winit `DroppedFile` 을 받는다. winit 0.30 은 Wayland 끌어 놓기가 없어 Linux Wayland 세션에서는 시작할 때 `WAYLAND_DISPLAY` 를 지워 Xwayland 로 띄운다.
- 창 아이콘은 `rust/packaging/n2md.png` 를 바이너리에 넣는다.

## n2md-cli

clap 파생 명령 두 개. `convert` 는 `get_converter` → `convert` → 파일 쓰기, `model-download` 는 `existing_model` 확인, 확인 질문, `download_model` 순서다. 경고와 진행률은 stderr, 결과 한 줄은 stdout 으로 낸다.

## Python 판과의 관계

Python 판(`main.py`, `gui_qt.py`, `converters/`)은 그대로 둔다. Rust 판 GUI 는 `gui_qt.py` 화면을 옮긴 것이고 다른 점은 다음과 같다.

- 메시지 상자 대신 상태바(경고색)에 안내를 표시한다.
- 경로 툴팁이 없다(줄인 경로만 표시).
- 아이콘은 이모지 대신 도형으로 그린다.
- 폴더 파일 수는 확장자·하위 폴더 선택을 바꿀 때도 다시 센다.
- 라이트 테마 색을 따로 둔다.
