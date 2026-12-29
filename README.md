# n2md — Nothing to Markdown

HWP·HWPX·PDF·Office·전자책·웹 문서와 이미지를 Markdown 으로 바꾸는 도구. Rust 와 Slint 로 만든 GUI(`n2md-gui`)와 CLI(`n2md`)를 제공한다. 한컴오피스·Python 없이 동작하고 원하면 내장 LLM 으로 결과의 Markdown 서식을 다듬는다.

![폴더 일괄 변환](docs/screenshots/rust-stage3-folder.png)

## 지원 형식

| 형식 | 확장자 | 방식 |
|---|---|---|
| 한글 | `.hwp` `.hwpx` | rhwp 로 직접 파싱. 쪽마다 되풀이되는 머리글·쪽 번호 제거 |
| PDF | `.pdf` | unpdf 로 글자 추출. 쪽당 글자가 20자 미만이면 그 쪽을 300dpi 로 그려 OCR. 안의 그림은 `<이름>_images/` 로 저장하고 링크 |
| Office | `.docx` `.pptx` `.xlsx` `.xls` `.csv` | markitdown-core |
| 전자책·웹 | `.epub` `.html` `.htm`, URL | markitdown-core, URL 은 받아서 HTML 로 변환 |
| 오픈문서·RTF | `.odt` `.rtf` | 자체 파서 |
| 이미지 | `.png` `.jpg` `.jpeg` (CLI 는 `.tiff` `.bmp` 도) | tesseract OCR (설치 필요) |
| 텍스트 | `.txt` | CLI 만. GUI 확장자 목록에는 없다 |

형식별 품질과 Python 판 비교는 [rust/COMPARE.md](rust/COMPARE.md).

## 설치

배포판은 GPU(Vulkan) 내장 엔진판 하나다. GPU 가 없거나 Vulkan 을 쓸 수 없으면 CPU 로 돈다. 다듬기 모델은 배포 파일에 없고 앱에서 받는다.

| 대상 | 파일 | 설치 |
|---|---|---|
| Linux x86_64 | `n2md-<버전>-x86_64.AppImage` (약 46MB), `install-appimage.sh` | 두 파일을 같은 폴더에 받고 `sh install-appimage.sh` 를 실행하면 앱 메뉴·아이콘과 `n2md` 명령(`~/.local/bin`)이 생긴다. 관리자 권한은 필요 없고 `--uninstall` 로 지운다. 설치 없이 `chmod +x n2md-*.AppImage` 후 바로 실행해도 된다. 인자 없이 실행하면 GUI, `convert`·`model-download` 를 붙이면 CLI |
| Windows x64 | `n2md-<버전>-x64.msi` | 실행하면 `C:\Program Files\n2md` 에 설치하고(관리자 권한) 시작 메뉴에 n2md 를 등록한다. 설치 폴더가 PATH 에 들어가 새 터미널에서 `n2md` 명령(CLI)을 쓸 수 있다. 제거는 설정의 앱 목록에서 한다. 함께 설치되는 `vulkan-1.dll` 은 GPU 드라이버가 없는 PC 용 Vulkan 로더 |
| Flatpak | `rust/packaging/io.github.from104.n2md.yml` | 매니페스트만 있다. 빌드는 아직 시험하지 않았다 |

배포 파일은 [GitHub 릴리스](https://github.com/from104/n2md/releases)(태그 `v*`, 첫 Rust 판은 `v0.2.0`)와 Actions 산출물로 나온다. 릴리스마다 `SHA256SUMS` 가 붙는다. 직접 빌드하는 방법은 [docs/building.md](docs/building.md).

### 시스템 요구사항

| 용도 | 최소 | 비고 |
|---|---|---|
| 변환만 | x86_64 Linux(CI 빌드는 glibc 2.35 이상) 또는 Windows 10 이상 | Linux GUI 는 X11 또는 Xwayland 가 필요하다. 최소 설치에 빠지기 쉬운 X11 보조 라이브러리(libxkbcommon-x11, libXcursor 등)는 AppImage 에 예비본이 있다 |
| 내장 엔진 다듬기 | RAM 4GB, 4코어, 디스크 2.6GB(모델) | 모델이 메모리를 2.7~3.1GB 쓴다. 4스레드 CPU 로 시험 문서 8개(17조각) 67초 |
| GPU 가속 (선택) | Vulkan 1.2 이상을 지원하는 GPU 와 드라이버 | 같은 문서 8개 22~24초(RTX 5060 Ti) |

## 사용법

### GUI

- **단일 파일**: "파일 추가" 또는 끌어 놓기로 파일을 모아 "변환 시작". 결과는 원본 옆(또는 "저장 폴더")에 `<이름>.md` 로 저장한다. 이름이 겹치면 `<이름> (1).md` 처럼 번호를 붙인다(CLI 는 출력 파일을 덮어쓴다).
- **폴더 일괄**: 폴더를 넣고 확장자와 "하위 폴더 포함"을 골라 한꺼번에 변환한다.
- **결과 열기**: 변환이 끝난 줄의 "열기"는 결과 파일을 시스템 기본 앱으로, "폴더"는 저장 폴더를 연다. 줄을 눌러도 열린다. 폴더 일괄은 "폴더"만 있고 저장 폴더를 연다.
- **다시 변환**: 변환이 끝난 줄의 "다시 변환"은 그 줄만, 모두 끝난 뒤의 큰 "다시 변환" 단추는 목록 전체를 지금 설정으로 다시 변환한다. 새로 넣은 항목이 섞여 있으면 "변환 시작"은 새 항목만, 목록 위 "모두 다시 변환"은 전체를 변환한다. 끝난 파일을 다시 끌어 놓으면 대기로 돌아간다. 이전 결과는 두고 번호를 붙여 새로 저장한다.
- **진행 상황**: 진행 막대와 로그, 상태바에 결과와 경고를 표시한다.
- **정보**: 버전, 라이선스, 함께 배포하는 라이브러리와 모델의 라이선스.
- 테마는 시스템 설정(다크·라이트)을 따른다.

![변환이 끝난 목록: 열기, 폴더, 다시 변환](docs/screenshots/rust-reconvert.png)

### CLI

```bash
n2md convert <입력 파일 또는 URL> [--output <출력.md>] [--model <모델>]
n2md model-download [--yes]
n2md --help | --version
```

| 명령·옵션 | 뜻 |
|---|---|
| `convert <입력>` | 파일 또는 URL 하나를 변환. 기본 출력은 `<입력 이름>.md` (URL 은 주소에서 이름을 만든다) |
| `--output <파일>` | 출력 Markdown 파일 |
| `--model <모델>` | 변환 뒤 LLM 으로 다듬는다. 값은 아래 "LLM 다듬기" |
| `model-download` | 내장 엔진용 모델을 받는다. `--yes` 면 확인을 묻지 않는다 |

## LLM 다듬기

변환 결과의 Markdown 서식(제목 표시, 목록, 줄바꿈)만 고친다. 낱말을 바꾸거나 더하고 빼지 않도록 지시하고 결과의 낱말이 원문과 다르거나 링크가 빠진 조각은 원문을 그대로 쓴다. 표와 그림 덩어리는 모델에 보내지 않는다. 실패하면 경고를 내고 다듬지 않은 결과를 저장한다.

GUI 에서는 단일 파일·폴더 일괄 페이지의 "LLM 으로 다듬기" 카드에서 켜고 백엔드를 고른다. 기본은 내장 엔진이고 모델은 처음 한 번 받아야 한다. 변환을 누르면 모델 파일·서버·API 키가 있는지 먼저 확인하고 없으면 변환을 시작하지 않고 카드에 까닭을 보인다. 이때 "다듬지 않고 변환"으로 이어 갈 수 있다. 설정은 `~/.config/n2md/settings.json`(Windows `%APPDATA%\n2md\settings.json`)에 저장한다. API 키는 저장하지 않는다.

| 백엔드 | CLI `--model` | 설명 |
|---|---|---|
| 내장 엔진 | `embedded`, 또는 `.gguf` 파일 경로 | 앱 안의 llama.cpp 로 GGUF 모델을 직접 돌린다. 서버가 필요 없다 |
| 로컬 서버 | `local`, 또는 서버의 모델 이름 | OpenAI 호환 `/v1/chat/completions` (Ollama, LM Studio, llama.cpp `llama-server`) |
| Gemini | `gemini-` 로 시작하는 이름 (예: `gemini-3.5-flash-lite`) | `GEMINI_API_KEY` 환경변수 필요 |
| OpenRouter | `openrouter/<모델 ID>` (예: `openrouter/anthropic/claude-haiku-5.5`) | 화면에서 저장한 키 또는 `OPENROUTER_API_KEY` 환경변수 필요 |

OpenRouter 는 GUI 에서 아래 다섯 모델을 단추로 고르고, 다른 모델은 "직접 입력"을 눌러 [모델 목록](https://openrouter.ai/models)의 ID 를 적는다. 문서 내용이 OpenRouter 와 모델 제공자로 전송된다. 보낸 글을 저장할 수 있는 제공자는 요청에서 뺀다(`data_collection: deny`). 맞는 제공자가 없으면 변환 결과를 다듬지 않고 까닭을 로그에 남긴다.

키는 GUI 의 "API 키" 칸에 넣고 저장한다. 운영체제 보안 저장소(Windows 자격 증명 관리자, Linux Secret Service)에 두고 설정 파일에는 쓰지 않는다. CLI 도 저장한 키를 쓴다. 저장한 키가 없으면 `OPENROUTER_API_KEY` 환경변수를 본다. 보안 저장소를 쓸 수 없으면 넣은 키를 그 실행에만 쓴다.

| 단추 | 모델 ID |
|---|---|
| Haiku | `anthropic/claude-haiku-5.5` |
| Luna | `openai/gpt-6-luna` |
| Helium | `google/gemini-helium` |
| GLM | `z-ai/glm-5.3-flash` |
| DeepSeek | `deepseek/deepseek-v4.1-flash` |

![LLM 다듬기 카드, OpenRouter](docs/screenshots/rust-llm-openrouter.png)

![LLM 다듬기 카드, 내장 엔진](docs/screenshots/rust-llm-embedded.png)

![모델이 없을 때의 안내](docs/screenshots/rust-llm-missing.png)

### 모델 받기 (내장 엔진)

GUI 내장 엔진 행의 "모델 받기" 단추 또는 `n2md model-download` 로 Gemma 4 E2B Q3_K_M(2.54GB, Apache-2.0, Hugging Face `unsloth/gemma-4-E2B-it-GGUF`)을 받는다.

- 받기 전에 크기, 저장 위치, 남은 공간, 라이선스와 Gemma 4 이용 약관 링크를 보여 주고 확인을 받는다.
- 저장 위치: `~/.local/share/n2md/models` (`XDG_DATA_HOME` 따름), Windows `%LOCALAPPDATA%\n2md\models`.
- 끊기거나 취소하면 `.part` 파일을 남겨 다음에 이어받는다. 다 받으면 sha256 을 저장소 값과 맞춰 보고 다르면 지운다.
- 같은 파일이 받는 곳이나 LM Studio 모델 폴더에 있으면 받지 않는다.

![모델 받기 확인](docs/screenshots/rust-model-ask.png)

내장 엔진은 모델 파일을 `N2MD_LLM_GGUF`, 받는 곳, `~/.cache/lm-studio/models`, `~/.lmstudio/models` 순으로 찾는다. 저사양 PC 용 모델 비교는 [rust/COMPARE.md](rust/COMPARE.md) 의 "저사양 PC 용 모델 비교".

### 환경변수

| 이름 | 뜻 | 기본값 |
|---|---|---|
| `GEMINI_API_KEY` | Gemini 키 | 없음 |
| `OPENROUTER_API_KEY` | OpenRouter 키 (화면에서 저장한 키가 없을 때) | 없음 |
| `N2MD_LLM_URL` | 로컬 서버 주소 | `http://localhost:11434/v1` |
| `N2MD_LLM_MODEL` | `--model local` 일 때 보낼 모델 이름 | `gemma4:e2b` |
| `N2MD_LLM_API_KEY` | 로컬 서버 키 (선택) | 없음 |
| `N2MD_LLM_CHUNK` | 한 번에 보낼 글자 수 | 2500 |
| `N2MD_LLM_GGUF` | 내장 엔진 모델 파일 | 자동 찾기 |
| `N2MD_LLM_THREADS` | 내장 엔진 CPU 스레드 | 논리 코어의 절반, 최대 8 |
| `N2MD_LLM_GPU_LAYERS` | 내장 엔진이 GPU 에 올릴 층 수 | GPU판 999(전부), 내장 그래픽만 있는 PC 는 0. `0` 이면 CPU 만 |
| `N2MD_TESSERACT` | tesseract 실행 파일 | `PATH`, Windows 기본 설치 경로 |
| `N2MD_OCR_LANG` | OCR 언어(`jpn+eng` 꼴, 설치된 것만 씀) | `kor+eng` 중 설치된 것 |
| `N2MD_WAYLAND` | `1` 이면 Wayland 로 띄움 (끌어 놓기 안 됨) | 끔 |

## OCR (선택)

이미지와 스캔 PDF 는 시스템 tesseract 를 부른다. 없으면 변환 결과에 설치 안내를 쓰고 나머지 형식은 그대로 동작한다. 언어는 기본으로 `kor+eng` 를 쓴다. 한국어를 앞에 두어야 한글 띄어쓰기가 맞는다. 다른 언어는 `N2MD_OCR_LANG` 으로 고른다. 한국어 언어팩이 없으면 GUI 기록과 변환 결과 앞에 경고를 쓴다.

```bash
# Debian·Ubuntu
sudo apt install tesseract-ocr tesseract-ocr-kor
# Fedora
sudo dnf install tesseract tesseract-langpack-kor
```

Windows 는 [UB Mannheim 설치판](https://github.com/UB-Mannheim/tesseract/wiki)을 설치하고 언어에서 Korean 을 고른다. `C:\Program Files\Tesseract-OCR` 는 자동으로 찾는다. 설치판 기본값(무인 설치 `/S` 포함)은 `eng`·`osd` 만 깔기 때문에 Korean 을 따로 골라야 한다. 관리자 권한 없이 언어를 더하려면 [tessdata_fast](https://github.com/tesseract-ocr/tessdata_fast) 의 `kor.traineddata` 와 `eng.traineddata` 를 `%USERPROFILE%\tessdata` (Linux 는 `~/tessdata`)에 둔다. 이 폴더는 `eng.traineddata` 가 있을 때만 쓴다.

## 알려진 제한

- Linux Wayland 세션에서는 끌어 놓기를 받기 위해 X11(Xwayland)로 띄운다. winit 0.30 이 Wayland 끌어 놓기를 지원하지 않기 때문이다. `N2MD_WAYLAND=1` 이면 Wayland 로 띄우고 끌어 놓기는 쓸 수 없다.
- Windows 판은 Windows 11 가상 머신(GPU 없음)에서만 시험했다. Flatpak 은 빌드 시험 전이다. macOS 판은 없다.
- 로컬 서버 백엔드는 LM Studio 로 시험했다. Ollama 기본값(`gemma4:e2b`)은 실제 Ollama 로 시험하지 않았다.
- 표가 많은 문서는 표를 다듬지 않으므로 표 서식은 변환기 결과 그대로다.
- 내장 엔진은 GPU 의 첫 실행에서 셰이더를 준비하느라 오래 걸릴 수 있다.

## 라이선스

n2md 는 MIT 라이선스다. 함께 배포하는 구성 요소:

- Slint: Royalty-free Desktop, Mobile, and Web Applications License 2.0. GUI "정보" 화면에 `AboutSlint` 를 표시한다. 원문 [rust/packaging/LICENSE-Slint-Royalty-free-2.0.md](rust/packaging/LICENSE-Slint-Royalty-free-2.0.md).
- 크레이트 라이선스 목록: [rust/THIRD_PARTY_LICENSES.html](rust/THIRD_PARTY_LICENSES.html). rhwp 의 JPEG 코드는 IJG 조건을 따른다(this software is based in part on the work of the Independent JPEG Group).
- 내장 엔진: llama.cpp (MIT). Windows 묶음의 `vulkan-1.dll`: Khronos Vulkan 로더(Apache-2.0).
- 다듬기 모델(받은 경우): Google Gemma 4 E2B, Apache-2.0, [Gemma 4 이용 약관](https://ai.google.dev/gemma/docs/gemma_4_license).
- tesseract 는 함께 배포하지 않는다(Flatpak 매니페스트만 포함, Apache-2.0).

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

## 개발 문서

- [docs/architecture.md](docs/architecture.md): 크레이트 구조, 변환기, LLM 다듬기 내부
- [docs/building.md](docs/building.md): 빌드, 기능 플래그, Vulkan, 패키징, 릴리스
- [docs/testing.md](docs/testing.md): 테스트, Python 판 비교, 검증용 환경변수
- [rust/COMPARE.md](rust/COMPARE.md): Python 판과의 결과·속도 비교, LLM·OCR 실측
- [docs/history/](docs/history/): GUI 프레임워크 조사, Slint 시제품 기록

## 레거시: Python 판

처음 판은 Python(customtkinter·PySide6 GUI, Typer CLI)이었고 저장소에 남아 있다. 새 기능은 Rust 판에만 넣는다.

```bash
pip install -r requirements.txt
python main.py convert <파일> [--output <출력>] [--model <모델>]
python gui_qt.py
python -m pytest tests/ -v
```

Python 판은 PyMuPDF·EbookLib 등 AGPL 의존성을 쓴다. Rust 판은 MIT·Apache 계열 라이선스만 쓴다.
