# n2md Rust 판 (4단계: 그림 내보내기·패키징·로컬 LLM)

| 크레이트 | 내용 |
|---|---|
| `n2md-core` | `Converter` trait, 확장자 → 변환기 매핑(`get_converter`), 저장 위치·이름 충돌 처리(`convert_file`), 폴더 수집(`collect_files`) |
| `n2md-gui` | Slint GUI. `gui_qt.py` 화면(사이드바, 단일 파일, 폴더 일괄, 진행 로그, 상태바)을 옮김 |
| `n2md-cli` | `n2md convert <입력> [--output 파일] [--model 모델]` |

## 변환 엔진

| 확장자 | 변환기 | 크레이트 (라이선스) |
|---|---|---|
| .hwp .hwpx | rhwp 쪽별 Markdown 을 합치고 정리 (쪽마다 되풀이되는 표·쪽 번호·그림 자리표 제거) | rhwp 0.9.2 (MIT) |
| .docx .pptx .xlsx .xls .csv .epub .html .htm .txt | markitdown-core. 시트 칸의 `NaN`·`120.0` 은 빈 칸·`120` 으로 바꿈 | markitdown-core 0.2.4 (MIT) |
| .odt | 자체 구현: content.xml 의 제목·문단·목록·표 | zip (MIT), quick-xml (MIT) |
| .rtf | 자체 구현: striprtf 방식, `\ansicpg`·`\uN` 처리 | encoding_rs (Apache-2.0/MIT) |
| .hwpx (rhwp 가 못 읽는 단순 파일) | Contents/section*.xml 의 글자만 뽑음 | zip, quick-xml |
| .pdf | unpdf 로 Markdown. 쪽당 글자가 20자 미만이면 쪽을 300dpi 로 그려 OCR (Python 판과 같은 기준). 2열 표로 잘못 잡힌 글머리표 목록은 목록으로 되돌림 | unpdf 0.57.1 (MIT) |
| .png .jpg .jpeg .tiff .bmp | 시스템 `tesseract` 실행 파일 호출. 설치된 언어 전부(`osd` 제외) 사용 | |
| URL | 받아서 HTML 변환 | ureq 3 (MIT/Apache-2.0) |

- `--model` 을 주면 변환 뒤 LLM 으로 다듬는다. 빈 `--model` 은 다듬지 않는다(Python 판과 같음). 실패하면 경고를 내고 원문을 저장한다.
  - 로컬(기본): OpenAI 호환 `/v1/chat/completions` 를 부른다. Ollama, llama.cpp `llama-server`, LM Studio 에서 쓸 수 있다. 모델은 앱에 넣지 않는다. `--model local` 이면 `N2MD_LLM_MODEL`(기본 `gemma4:e2b`)을, 그 밖의 이름이면 그 이름을 모델로 보낸다. 주소는 `N2MD_LLM_URL`(기본 `http://localhost:11434/v1`), 키가 필요한 서버는 `N2MD_LLM_API_KEY`.
    - LM Studio: `N2MD_LLM_URL=http://localhost:1234/v1`, 모델 `google/gemma-4-e2b` 로 실측했다. Ollama 기본값(`gemma4:e2b`, 11434)은 실제 Ollama 로는 시험하지 않았다.
    - 로컬 백엔드는 문서를 2500자(`N2MD_LLM_CHUNK`) 안팎 조각으로 나눠 보낸다. 표·그림 덩어리는 보내지 않는다. 결과의 낱말이 원문과 다르거나 링크가 빠진 조각은 원문을 쓰고 경고를 낸다.
    - 생각 모드 끄기(`reasoning_effort: none`, `chat_template_kwargs.enable_thinking: false`)를 함께 보낸다. 서버가 400 으로 거절하면 빼고 다시 보낸다.
  - Gemini: 이름이 `gemini` 로 시작하면 Gemini REST 를 부른다(예: `--model gemini-2.5-flash`). 키는 `GEMINI_API_KEY` 환경변수에서만 읽는다. Python 판 기본 모델 `gemini-1.5-flash` 는 서비스가 끝났다.
- PDF 안 그림은 Python 판처럼 PDF 옆 `<이름>_images/<파일명>-<쪽-1>-<번호>.png` 로 저장하고 링크한다(JPEG 는 PNG 로 다시 쓴다, 64px 미만 그림은 뺀다). 그림이 없으면 폴더를 만들지 않는다.
- OCR 은 libtesseract 링크(leptess) 대신 실행 파일 호출을 쓴다. leptess 는 Windows 에서 tesseract·leptonica 를 vcpkg 로 빌드해 DLL 을 함께 배포해야 한다. 실행 파일 호출은 UB Mannheim 설치판만 있으면 되고(`C:\Program Files\Tesseract-OCR` 자동 탐색, `N2MD_TESSERACT` 로 지정 가능), 없어도 n2md 는 뜨며 Python 판과 같은 설치 안내를 결과에 쓴다. `~/tessdata` 에 언어 팩이 있으면 `TESSDATA_PREFIX` 로 쓴다.
- Python 브리지는 기본 경로에서 뺐다. `N2MD_PY_FALLBACK=1` 이면 Rust 변환이 실패할 때만 `main.py` 로 다시 시도한다.
- `.txt` 는 Rust 판에서만 변환된다 (Python 판 미지원). GUI 확장자 목록에는 넣지 않았다.
- Python 판 출력과 비교: `N2MD_PYTHON=../.venv/bin/python cargo run --release -p n2md-core --example compare -- <출력 폴더> <파일...>`

| 환경변수 | 뜻 | 기본값 |
|---|---|---|
| `N2MD_PY_FALLBACK` | `1` 이면 Rust 변환 실패 시 Python 브리지로 다시 시도 | 끔 |
| `N2MD_TESSERACT` | tesseract 실행 파일 | PATH, Windows 기본 설치 경로 |
| `N2MD_LLM_URL` | 로컬 LLM 서버 주소 | `http://localhost:11434/v1` |
| `N2MD_LLM_MODEL` | `--model local` 일 때 모델 | `gemma4:e2b` |
| `N2MD_LLM_API_KEY` | 로컬 서버 키 (선택) | 없음 |
| `N2MD_LLM_CHUNK` | 로컬 LLM 한 번에 보낼 글자 수 | 2500 |
| `N2MD_LLM_GGUF` | 내장 엔진 모델 파일 | 자동 찾기 |
| `N2MD_LLM_THREADS` | 내장 엔진 CPU 스레드 | 논리 코어 절반, 최대 8 |
| `N2MD_LLM_GPU_LAYERS` | 내장 엔진 GPU 층 수 | CPU 판 0 |
| `GEMINI_API_KEY` | Gemini 키 | 없음 |
| `N2MD_PYTHON` | 대체 경로용 Python 실행 파일 | 저장소의 `venv`, `.venv`, `python3`, `python` 중 `import typer, converters` 가 되는 첫 번째 |
| `N2MD_PY_ROOT` | `main.py` 가 있는 폴더 | 실행 파일 위치·현재 폴더에서 위로 찾음 |

저장소의 `venv/` 는 시스템 Python 이 3.12 → 3.14 로 바뀌어 깨져 있다. 브리지는 `.venv/`(python3.14, `requirements.txt`)를 쓴다.

## 빌드·실행

```bash
cd rust
cargo build --release
target/release/n2md-gui [파일·폴더 ...]
target/release/n2md convert 문서.hwpx --output 결과.md
```

배포용은 `cargo build --profile dist --features n2md-gui/embedded-llm-vulkan,n2md-cli/embedded-llm-vulkan` (opt-level s, fat LTO, codegen-units 1) 로 만들고 결과는 `target/dist/` 에 생긴다. 아래 표는 내장 엔진 없이 잰 값이다. GPU판 크기는 "패키징" 참고.

| 프로필 (리눅스 x86_64, strip) | CLI | GUI | 빌드 | 116쪽 PDF / HWP 예제 변환 |
|---|---|---|---|---|
| release (opt 3, thin LTO) | 34.2MB | 52.7MB | 약 2분 | 0.25초 / 0.76초 |
| release + fat LTO, cgu 1 | 30.2MB | 44.7MB | 약 14분 | 0.25초 / 0.95초 |
| **dist** (opt s, fat LTO, cgu 1) | 23.7MB | 35.5MB | 약 11분 | 0.21~0.32초 / 0.74~1.2초 |
| opt z, fat LTO, cgu 1 | 22.3MB | 33.3MB | 약 9분 | 0.24초 / 1.75초 |

크기 대부분은 rhwp 다(rhwp 단독 시험 바이너리 24MB). rhwp 는 이미 `default-features = false` 이고 더 끌 기능이 없다.

## 내장 LLM 엔진 (`embedded-llm` 기능, 배포판은 `embedded-llm-vulkan`)

`cargo build --release --features n2md-gui/embedded-llm,n2md-cli/embedded-llm` 로 빌드하면 llama.cpp(llama-cpp-2 0.1.161, MIT)가 바이너리에 들어가 서버 없이 GGUF 모델을 직접 돌린다. 기능을 켜지 않은 빌드는 이전과 같다.

- `--model embedded`: `N2MD_LLM_GGUF`, `~/.local/share/n2md/models`, `~/.cache/lm-studio/models`, `~/.lmstudio/models` 순으로 GGUF 를 찾는다(Gemma 4 E2B Q3_K_M, 그다음 Q4_K_M 을 먼저 고른다, mmproj 제외). `--model <경로>.gguf` 면 그 파일을 쓴다.
- 모델은 문서를 다듬는 동안만 올리고 끝나면 내린다. 문맥 8192 토큰.
- `N2MD_LLM_THREADS`: CPU 스레드(기본 논리 코어의 절반, 최대 8). 논리 코어 12개를 모두 쓰면 4~6개일 때보다 수십 배 느렸다.
- `N2MD_LLM_GPU_LAYERS`: GPU 에 올릴 층 수. CPU 판은 0, Vulkan 판은 999(모두).
- 바이너리 증가: CLI 34.7→39.8MB, GUI 53.6→58.8MB (release). 처음 빌드 약 6분.
- Gemma 4 의 대화 틀은 llama.cpp 내장 목록에 없어 직접 만든다. Qwen3 처럼 생각 블록을 쓰는 모델은 빈 생각 블록을 채워 생각 모드를 끈다.
- 모델 비교와 추천은 `COMPARE.md` 의 "저사양 PC 용 모델 비교".

### GPU 가속 (Vulkan, `embedded-llm-vulkan` 기능)

`--features n2md-gui/embedded-llm-vulkan,n2md-cli/embedded-llm-vulkan` 로 빌드한다. 빌드에 Vulkan 개발 파일(`libvulkan-dev`), 셰이더 컴파일러 `glslc`, SPIRV-Headers 가 필요하다. 배포판 꾸러미가 없으면 SPIRV-Headers 를 받아 설치한 뒤 `SPIRV-Headers_ROOT=<접두사>` 와 `CXXFLAGS=-I<접두사>/include` 를 준다(llama-cpp-sys-2 의 cmake 가 헤더 경로를 넘기지 않는다).

- 바이너리: CLI 39.8MB(CPU 판)→75.3MB. 셰이더가 바이너리에 들어간다. 실행에는 Vulkan 로더(`libvulkan.so.1`)만 있으면 된다.
- 속도(RTX 5060 Ti, Gemma 4 E2B Q3_K_M, 8문서 17조각): GPU 22.4s, 같은 바이너리 CPU 4스레드 67.4s. 첫 실행은 셰이더 준비로 더 걸린다(174.7s, 다음부터 캐시).
- Vulkan 장치가 없으면(`VK_ICD_FILENAMES` 를 없는 파일로 지정해 시험) llama.cpp 가 CPU 로 돌려 그대로 끝난다.

### 모델 받기

- CLI: `n2md model-download [--yes]`. GUI: 내장 엔진 행의 "모델 받기" 단추. 받기 전에 크기(2.54GB), 저장 위치, 남은 공간, 모델 라이선스(Apache-2.0)와 Gemma 4 이용 약관 링크를 보여 주고 확인을 받는다.
- 받는 모델: Gemma 4 E2B Q3_K_M (`unsloth/gemma-4-E2B-it-GGUF`, mmproj 제외). 받는 곳 `~/.local/share/n2md/models`(`XDG_DATA_HOME` 따름), Windows `%LOCALAPPDATA%\n2md\models`.
- 같은 이름·크기의 파일이 받는 곳이나 LM Studio 폴더에 있으면 받지 않는다.
- `.part` 로 받고 끊기거나 취소하면 남겨 두었다가 다음에 Range 요청으로 이어받는다. 끝나면 sha256 을 저장소 값과 맞춰 보고, 다르면 `.part` 를 지운다. 받기 전에 남은 공간(필요량+256MB)을 확인한다.
- 실측(gofu): 78%에서 끊은 뒤 이어받기 9s, sha256 일치. GUI 로 처음부터 받기 73MB/s 안팎.

![모델 받기 확인](../docs/screenshots/rust-model-ask.png)
![모델 받는 중](../docs/screenshots/rust-model-download.png)

## GUI 의 LLM 다듬기

단일 파일·폴더 일괄 페이지에 "LLM 으로 다듬기" 카드가 있다. 켜면 백엔드(로컬 OpenAI 호환 / 내장 엔진 / Gemini)를 고르고. 내장 엔진은 `embedded-llm` 빌드에서만 보이고, 모델 파일 칸을 비우면 찾은 모델을 쓴다, 로컬이면 서버 주소와 모델 이름을 적는다. "Ollama"·"LM Studio" 단추는 기본 주소(11434·1234)를 채운다. 설정은 `~/.config/n2md/settings.json`(Windows `%APPDATA%\n2md\settings.json`)에 저장한다. API 키는 저장하지 않고 `GEMINI_API_KEY` 환경변수만 쓴다. 키가 없으면 카드와 로그에 알린다. 다듬기 경고는 진행 상황 로그에 나온다.

## 패키징

배포판은 GPU(Vulkan) 내장 엔진판 하나다(`embedded-llm-vulkan` 기능).

- GPU 가 없거나 Vulkan 장치를 못 찾으면 CPU 로 다듬는다. 변환 자체는 GPU·모델과 상관없다.
- 다듬기 모델은 배포 파일에 넣지 않는다. 앱의 "모델 받기"(또는 `n2md model-download`)로 한 번 받는다(2.54GB).
- 로컬 서버(Ollama·LM Studio)와 Gemini 백엔드는 그대로 쓸 수 있다.

| 대상 | 파일 | 상태 |
|---|---|---|
| Linux AppImage | `packaging/build_appimage.sh` | `APPIMAGE_RUNTIME=<type2 런타임> packaging/build_appimage.sh` → `dist/n2md-<버전>-x86_64.AppImage`(46.4MB, 안의 dist 바이너리 CLI 64.2MB·GUI 76.3MB). 기본 `FEATURES` 가 GPU판이다. 첫 인자가 `convert`·`model-download` 면 CLI, 아니면 GUI |
| Flatpak | `packaging/io.github.from104.n2md.yml` | 미리 빌드한 GPU판 dist 바이너리를 넣는 방식, tesseract 모듈 포함. Vulkan 로더는 freedesktop 런타임에 있다. 빌드 시험은 하지 않았다 |
| Windows | CI(MSVC) `.github/workflows/rust-release.yml` | Vulkan SDK 1.4.335 와 SPIRV-Headers 를 설치하고 GPU판을 빌드한다. `vulkan-1.dll`(VulkanRT, Apache-2.0)을 exe 옆에 묶는다. CI 는 아직 돌려 보지 않았다 |
| Windows (크로스) | `cargo build --target x86_64-pc-windows-gnu` | mingw-w64. 내장 엔진 없는 판은 된다(GUI 30.0MB, CLI 21.7MB, Windows 시스템 DLL 만 씀, 실행 시험은 안 함). GPU판은 아래처럼 링크에서 막혀 CI(MSVC)에 맡긴다 |
| 데스크톱 항목 | `packaging/io.github.from104.n2md.desktop`, `.metainfo.xml`, `n2md.png`, `n2md.ico` | |

### mingw 크로스 GPU판 시도 (실패)

- `VULKAN_SDK` 를 흉내 낸 폴더(시스템 Vulkan 헤더, SPIRV-Headers, VulkanRT 의 `vulkan-1.dll` 로 만든 가져오기 라이브러리, `glslc`)를 주면 cmake 의 `FindVulkan` 이 교차 빌드의 find-root 제한 때문에 라이브러리를 못 찾는다.
- cmake 툴체인 파일(`CMAKE_TOOLCHAIN_FILE_x86_64_pc_windows_gnu`)로 `Vulkan_LIBRARY` 를 직접 주면 llama.cpp·셰이더까지 컴파일되지만, 최종 링크에서 ggml 심볼(`ggml_add` 등)을 못 찾는다. 툴체인 파일을 주면 llama-cpp-sys-2 가 ggml 정적 라이브러리를 링크 목록에 올리는 경로가 달라지는 것으로 보인다.
- Windows GPU판은 CI 의 MSVC 빌드로 만든다. llama-cpp-sys-2 의 Windows 분기는 `VULKAN_SDK/Lib/vulkan-1.lib` 를 링크한다.

### Vulkan 로더를 넣을지

- 원칙은 시스템 로더(`libvulkan.so.1`)를 쓰는 것이다. 로더는 드라이버(ICD)를 찾아 붙이는 얇은 층이고, 데스크톱 배포판은 Mesa 와 함께 거의 늘 깔려 있다.
- 다만 바이너리가 `libvulkan.so.1` 에 동적 링크되어 있어 로더가 아예 없으면 실행조차 안 된다(확인: 로더를 빈 파일로 가리면 `file too short` 로 시작 실패). 그래서 AppImage 에 예비본(`usr/lib/vulkan-fallback`, 빌드 기계의 로더)을 넣고, `AppRun` 은 시스템 로더가 없거나 비어 있을 때만 그 경로를 `LD_LIBRARY_PATH` 에 더한다.
- 같은 조건(시스템 로더를 가린 이름공간)에서 `AppRun` 으로 변환·내장 엔진 다듬기 모두 성공했다.
- AppImage(dist) GPU 다듬기 실측: 8문서 23.8s / 22.7s (release 판 22.4s 와 같은 수준).
- Windows 는 GPU 드라이버가 `vulkan-1.dll` 을 깔지만 드라이버 없는 가상 머신 등을 위해 exe 옆에 넣는다. exe 폴더가 먼저 검색되므로 이 로더가 쓰이고, 드라이버(ICD)는 레지스트리에서 찾는다.

창 아이콘은 `packaging/n2md.png` 를 바이너리에 넣어 쓴다.

## 라이선스 표기

- n2md: MIT.
- Slint 는 Royalty-free Desktop, Mobile, and Web Applications License 2.0 으로 쓴다. 이 라이선스 2(a) 조건에 따라 GUI 사이드바의 "정보" 화면에 `AboutSlint` 위젯을 표시한다. 원문은 `packaging/LICENSE-Slint-Royalty-free-2.0.md` 이며 AppImage 의 `usr/share/doc/n2md/` 에 함께 넣는다.
- 그 밖의 크레이트: `THIRD_PARTY_LICENSES.html` (`cargo about generate about.hbs -o THIRD_PARTY_LICENSES.html` 로 다시 만든다. Slint 크레이트는 라이선스 파일이 크레이트에 없어 이 목록에서 빠지고 위 원문으로 대신한다).
- rhwp 가 쓰는 JPEG 부호기·해독기(rhwp-jpeg-encoder, rhwp-zune-jpeg)는 IJG 라이선스를 함께 따른다: this software is based in part on the work of the Independent JPEG Group.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

## 파일 드롭

winit 의 `WindowEvent::DroppedFile` 을 `slint::winit_030::WinitWindowAccessor::on_winit_window_event` 로 받는다. winit 0.30 은 Wayland 드롭을 구현하지 않았으므로, 리눅스 Wayland 세션에서는 시작할 때 `WAYLAND_DISPLAY` 를 지워 X11(Xwayland) 로 띄운다. `N2MD_WAYLAND=1` 이면 Wayland 그대로 띄우고 상태바에 "드래그 앤 드롭 미지원" 을 표시한다.

- 단일 파일 페이지: 드롭한 파일을 목록에 추가
- 폴더 일괄 페이지: 폴더는 그대로, 파일은 상위 폴더로 추가

## 검증용 환경변수 (GUI)

`N2MD_THEME=dark|light`, `N2MD_PAGE=1`, `N2MD_SUBFOLDERS=1`, `N2MD_AUTOSTART=single|folder|model-ask|model-get`, `N2MD_DEBUG=1`

## Qt 판과 다른 점

- 메시지 상자 대신 상태바(경고색)에 안내를 표시한다.
- 경로 툴팁이 없다(줄인 경로만 표시).
- 아이콘은 이모지 대신 도형으로 그린다.
- 폴더 파일 수는 확장자 선택·하위 폴더 체크를 바꿀 때도 다시 센다. 확장자 비교는 대소문자를 가리지 않는다(Qt 판의 하위 폴더 검색은 소문자만 찾았다).
- 라이트 테마 색을 따로 둔다(Qt 판은 다크 색만 있었다).
