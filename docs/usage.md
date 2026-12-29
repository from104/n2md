# 사용 안내

설치부터 변환, LLM 다듬기, OCR, 문제 해결까지 다룬다. 짧은 소개는 [README](../README.md).

- [설치·갱신·제거](#설치갱신제거)
- [GUI](#gui)
- [CLI](#cli)
- [LLM 다듬기](#llm-다듬기)
- [OCR](#ocr)
- [파일 위치](#파일-위치)
- [외부로 나가는 데이터](#외부로-나가는-데이터)
- [환경변수](#환경변수)
- [문제 해결](#문제-해결)

## 설치·갱신·제거

배포 파일은 [GitHub 릴리스](https://github.com/from104/n2md/releases)에 있다.

### Windows

1. `n2md-<버전>-x64.msi` 를 받아 실행한다. 관리자 권한이 필요하다.
2. `C:\Program Files\n2md` 에 설치되고 시작 메뉴에 n2md 가 등록된다.
3. 설치 폴더가 시스템 PATH 에 들어간다. 새로 연 터미널에서 `n2md` 명령을 쓴다.

갱신은 새 MSI 를 그대로 실행한다. 이전 판은 자동으로 제거된다. 더 낮은 버전은 설치되지 않는다. 제거는 설정의 앱 목록에서 한다.

함께 설치되는 `vulkan-1.dll` 은 GPU 드라이버가 없는 PC 에서도 시작하게 하는 Vulkan 로더다.

### Linux

`n2md-<버전>-x86_64.AppImage` 와 `install-appimage.sh` 를 같은 폴더에 받는다.

```bash
sh install-appimage.sh
```

관리자 권한은 필요 없다. 만드는 것은 다음과 같다.

| 경로 | 내용 |
|---|---|
| `~/.local/opt/n2md/n2md-x86_64.AppImage` | AppImage 사본 |
| `~/.local/bin/n2md` | CLI 실행 스크립트. 다른 프로그램의 `n2md` 가 이미 있으면 만들지 않는다 |
| `~/.local/share/applications/`, `~/.local/share/icons/` | 앱 메뉴 항목과 아이콘 |

갱신은 새 AppImage 를 받아 같은 명령을 다시 실행한다. 제거:

```bash
sh install-appimage.sh --uninstall
```

설치하지 않고 바로 실행할 수도 있다. 인자 없이 실행하면 GUI, `convert`·`model-download` 를 붙이면 CLI 다.

```bash
chmod +x n2md-*-x86_64.AppImage
```

```bash
./n2md-*-x86_64.AppImage
```

### 받은 파일 확인

릴리스의 `SHA256SUMS` 를 같은 폴더에 받아 맞춰 본다.

```bash
sha256sum -c --ignore-missing SHA256SUMS
```

Windows 는 PowerShell 의 `Get-FileHash <파일>` 값을 `SHA256SUMS` 와 비교한다.

### 제거 뒤 남는 것

설정, 받은 다듬기 모델(2.54GB), 저장한 OpenRouter 키는 제거해도 남는다. 키는 제거하기 전에 GUI 의 "지우기"로 지운다. 나머지는 [파일 위치](#파일-위치)의 폴더를 지운다.

## GUI

![빈 화면](screenshots/rust-empty.png)

### 단일 파일

1. "파일 추가"를 누르거나 파일을 창에 끌어 놓는다.
2. 필요하면 "저장 위치"를 고른다. 비우면 원본 옆에 저장한다.
3. "변환 시작"을 누른다.

결과는 `<이름>.md` 다. 같은 이름이 있으면 덮어쓰지 않고 `<이름> (1).md` 처럼 번호를 붙인다.

![변환이 끝난 목록](screenshots/rust-reconvert.png)

### 폴더 일괄

폴더를 넣으면 고른 확장자의 파일 수를 센다. "확장자"의 "변경"에서 대상 형식을 고르고 "하위 폴더까지 포함"을 켜거나 끈다. 저장 위치를 비우면 입력 폴더 안에 저장한다. 하위 폴더를 포함하면 저장 위치에도 같은 폴더 구조를 만든다. 파일을 놓으면 그 파일이 든 폴더가 들어간다.

`.txt`·`.tiff`·`.bmp` 는 확장자 목록에 없어 폴더 일괄로는 변환하지 않는다. 단일 파일에서 끌어 놓거나 파일 고르기의 "모든 파일"로 넣는다.

![폴더 일괄 변환](screenshots/rust-folder-light.png)

![확장자 고르기](screenshots/rust-exts.png)

### 결과 열기

- "열기": 결과 파일을 시스템 기본 앱으로 연다. 줄을 눌러도 열린다.
- "폴더": 저장 폴더를 연다. 폴더 일괄에는 "폴더"만 있다.
- 파일을 옮겼거나 연결된 앱이 없으면 상태 줄에 표시한다.

### 다시 변환

| 단추 | 대상 |
|---|---|
| 줄의 "다시 변환" | 그 줄 하나 |
| 모두 끝난 뒤 오른쪽 아래의 "다시 변환" | 목록 전체 |
| "변환 시작" | 새로 넣은 항목만 |
| 목록 위 "모두 다시 변환" | 새 항목이 섞여 있을 때 목록 전체 |

지금 설정으로 변환하고 이전 결과는 그대로 둔다. 끝난 파일을 다시 끌어 놓으면 대기로 돌아간다.

### 상태와 로그

완료 문구에 성공 수와 경고 수가 나온다. 경고(다듬기 실패, OCR 없음 등)의 내용은 "로그"를 펼쳐 본다. 로그는 파일로 저장하지 않는다.

테마는 시스템 설정을 따르고 오른쪽 위 단추로 바꾼다. 그 옆 단추는 버전과 라이선스를 보이는 정보 화면이다.

![정보 화면](screenshots/rust-about.png)

## CLI

```bash
n2md convert <입력 파일 또는 URL> [--output <출력.md>] [--model <모델>]
```

```bash
n2md model-download [--yes]
```

| 명령·옵션 | 뜻 |
|---|---|
| `convert <입력>` | 파일 또는 URL 하나를 변환한다. 기본 출력은 입력 파일 옆의 `<이름>.md`. URL 은 주소로 이름을 만들어 현재 폴더에 저장한다 |
| `--output <파일>` | 출력 파일. 폴더가 없으면 만든다 |
| `--model <모델>` | 변환 뒤 LLM 으로 다듬는다. 값은 [엔진 고르기](#엔진-고르기) |
| `model-download` | 내장 엔진용 모델을 받는다. `--yes` 면 확인을 묻지 않는다 |

GUI 와 다른 점:

- 출력 파일이 이미 있으면 덮어쓴다.
- URL 도 변환한다.
- 다듬기 엔진을 미리 확인하지 않는다. 쓸 수 없으면 경고를 내고 다듬지 않은 결과를 저장한다.

결과 한 줄은 stdout, 경고와 진행률은 stderr 로 낸다. 변환에 실패하면 종료 코드가 0 이 아니다. 다듬기만 실패하면 0 이다.

여러 파일은 셸에서 되풀이한다.

```bash
for f in *.hwp; do n2md convert "$f"; done
```

## LLM 다듬기

변환 결과의 Markdown 서식(제목, 목록, 문단, 줄바꿈)을 고친다. 기본은 꺼져 있다. GUI 에서는 "LLM 다듬기" 스위치를 켜고 엔진을 고른다.

### 엔진 고르기

| 엔진 | CLI `--model` | 필요한 것 | 문서가 나가는 곳 |
|---|---|---|---|
| 내장 엔진 (GUI 기본) | `embedded`, 또는 `.gguf` 파일 경로 | 모델 파일 2.54GB | 없음 |
| 로컬 서버 | `local`, 또는 서버의 모델 이름 | OpenAI 호환 서버(Ollama, LM Studio, `llama-server`) | 지정한 서버 |
| Gemini | `gemini-` 로 시작하는 이름 (기본 `gemini-3.5-flash-lite`) | `GEMINI_API_KEY` 환경변수 | Google |
| OpenRouter | `openrouter/<모델 ID>` | API 키 | OpenRouter 와 모델 제공자 |

### 원문 보존

내장 엔진, 로컬 서버, OpenRouter 는 다음과 같이 원문을 지킨다.

- 표와 그림은 모델에 보내지 않고 자리만 알린다.
- 결과의 낱말이나 그 순서가 원문과 다르거나 링크가 빠진 조각은 원문을 쓴다.
- 답을 받지 못한 조각도 원문을 쓴다. 되돌린 조각 수와 까닭은 경고로 낸다.

**Gemini 는 이 검사를 거치지 않는다.** 표와 그림을 포함한 문서 전체를 보내고 받은 답을 그대로 저장한다. 문장이 바뀔 수 있으므로 원문 그대로가 필요한 문서에는 다른 엔진을 쓴다.

### 변환 전 확인

GUI 는 변환을 누르면 모델 파일, 서버 응답, API 키가 있는지 먼저 본다. 없으면 변환하지 않고 까닭을 보인다. "다듬지 않고 변환"으로 이어 갈 수 있다.

![모델이 없을 때의 안내](screenshots/rust-llm-missing.png)

### 내장 엔진

앱 안의 llama.cpp 로 GGUF 모델을 돌린다. 서버가 필요 없다. 모델은 Gemma 4 E2B Q3_K_M(2.54GB, Apache-2.0, Hugging Face `unsloth/gemma-4-E2B-it-GGUF`)이고 처음 한 번 받는다.

![내장 엔진](screenshots/rust-llm-embedded.png)

"모델 받기" 또는 `n2md model-download` 를 쓴다. 받기 전에 크기, 저장 위치, 남은 공간, 라이선스를 보이고 확인을 받는다.

![모델 받기 확인](screenshots/rust-model-ask.png)

![모델 받는 중](screenshots/rust-model-download.png)

- 끊기거나 취소하면 `.part` 파일이 남고 다음에 이어받는다.
- 다 받으면 sha256 을 맞춰 보고 다르면 지운다.
- 같은 파일이 받는 곳이나 LM Studio 모델 폴더에 있으면 받지 않는다.
- 모델 파일은 `N2MD_LLM_GGUF`, 받는 곳, `~/.cache/lm-studio/models`, `~/.lmstudio/models` 순으로 찾는다.

GPU 는 Vulkan 으로 쓴다. Vulkan 장치가 없으면 CPU 로 돈다. 내장 그래픽만 있으면 CPU 를 고르게 되어 있으나 실제 PC 에서 자동 선택은 아직 확인하지 않았다. `N2MD_LLM_GPU_LAYERS` 로 직접 정할 수 있다. `0` 은 CPU, `999` 는 GPU 다.

### 로컬 서버

OpenAI 호환 `/v1/chat/completions` 서버를 미리 띄운다. GUI 에서 서버 주소와 모델 이름을 적는다. 기본값은 Ollama 의 `http://localhost:11434/v1` 과 `gemma4:e2b` 다.

![로컬 서버](screenshots/rust-llm-local.png)

### Gemini

`GEMINI_API_KEY` 환경변수를 두고 앱을 시작한다. 키를 넣는 칸은 없다.

![Gemini](screenshots/rust-llm-gemini.png)

### OpenRouter

1. [openrouter.ai](https://openrouter.ai) 에서 API 키를 만든다. 사용료는 OpenRouter 계정에 청구된다.
2. GUI 의 "API 키" 칸에 넣고 "저장"을 누른다.
3. 모델을 고른다. 다른 모델은 "직접 입력"을 눌러 [모델 목록](https://openrouter.ai/models)의 ID 를 적는다.

| 단추 | 모델 ID |
|---|---|
| Haiku | `anthropic/claude-haiku-5.5` |
| Luna | `openai/gpt-6-luna` |
| Helium | `google/gemini-helium` |
| GLM | `z-ai/glm-5.3-flash` |
| DeepSeek | `deepseek/deepseek-v4.1-flash` |

![OpenRouter](screenshots/rust-llm-openrouter.png)

키는 운영체제 보안 저장소(Windows 자격 증명 관리자, Linux Secret Service)에 둔다. 설정 파일과 로그에는 쓰지 않는다. CLI 도 이 키를 쓴다. 저장한 키가 없으면 `OPENROUTER_API_KEY` 환경변수를 본다. 보안 저장소를 쓸 수 없으면 넣은 키를 그 실행에만 쓴다. "지우기"는 저장한 키를 지운다.

요청에는 보낸 글을 저장할 수 있는 제공자를 빼라는 조건(`data_collection: deny`)을 넣는다. 맞는 제공자가 없으면 다듬지 않고 까닭을 로그에 남긴다.

## OCR

이미지와 스캔 PDF 는 따로 설치한 [Tesseract](https://github.com/tesseract-ocr/tesseract) 로 읽는다. PDF 는 쪽마다 글자 수를 보고 20자 미만인 쪽만 OCR 한다. Tesseract 가 없으면 결과에 설치 안내를 쓰고 경고를 낸다.

Debian·Ubuntu:

```bash
sudo apt install tesseract-ocr tesseract-ocr-kor
```

Fedora:

```bash
sudo dnf install tesseract tesseract-langpack-kor
```

Windows 는 [UB Mannheim 설치판](https://github.com/UB-Mannheim/tesseract/wiki)을 쓴다. 기본값(무인 설치 `/S` 포함)은 영어만 깔므로 설치 중 언어에서 Korean 을 고른다. `C:\Program Files\Tesseract-OCR` 는 자동으로 찾는다.

관리자 권한 없이 언어를 더하려면 [tessdata_fast](https://github.com/tesseract-ocr/tessdata_fast) 의 `kor.traineddata` 와 `eng.traineddata` 를 `%USERPROFILE%\tessdata`(Linux `~/tessdata`)에 둔다. 이 폴더는 `eng.traineddata` 가 있을 때만 쓴다.

언어는 `kor+eng` 중 설치된 것을 쓴다. 한국어가 앞에 있어야 한글 띄어쓰기가 맞는다. 다른 언어는 `N2MD_OCR_LANG=jpn+eng` 처럼 지정한다.

## 파일 위치

| 내용 | Linux | Windows |
|---|---|---|
| 설정 | `~/.config/n2md/settings.json` (`XDG_CONFIG_HOME` 따름) | `%APPDATA%\n2md\settings.json` |
| 다듬기 모델 | `~/.local/share/n2md/models` (`XDG_DATA_HOME` 따름) | `%LOCALAPPDATA%\n2md\models` |
| OpenRouter 키 | Secret Service 의 `n2md` 항목 | 자격 증명 관리자의 `n2md` 항목 |
| PDF 안의 그림 | 입력 PDF 옆 `<이름>_images/` | 같음 |

설정 파일에는 다듬기 스위치, 엔진, 모델, 서버 주소만 들어간다. 변환할 때와 창을 닫을 때 저장하므로 앱이 켜진 동안 직접 고친 내용은 덮어써진다.

## 외부로 나가는 데이터

문서 변환과 OCR 은 PC 안에서 한다. 네트워크를 쓰는 경우는 다음뿐이다.

| 동작 | 보내는 곳 | 보내는 것 |
|---|---|---|
| CLI 로 URL 변환 | 그 주소 | 페이지 요청 |
| 모델 받기 | Hugging Face | 파일 요청 |
| 로컬 서버 다듬기 | 지정한 서버 | 표·그림을 뺀 문서 글 |
| Gemini 다듬기 | Google | 문서 전체 |
| OpenRouter 다듬기 | OpenRouter 와 모델 제공자 | 표·그림을 뺀 문서 글 |

사용 통계와 자동 갱신 확인은 없다.

## 환경변수

| 이름 | 뜻 | 기본값 |
|---|---|---|
| `GEMINI_API_KEY` | Gemini 키 | 없음 |
| `OPENROUTER_API_KEY` | OpenRouter 키 (저장한 키가 없을 때) | 없음 |
| `N2MD_LLM_URL` | 로컬 서버 주소 | `http://localhost:11434/v1` |
| `N2MD_LLM_MODEL` | `--model local` 일 때 보낼 모델 이름 | `gemma4:e2b` |
| `N2MD_LLM_API_KEY` | 로컬 서버 키 (선택) | 없음 |
| `N2MD_LLM_CHUNK` | 한 번에 보낼 글자 수 | 2500 |
| `N2MD_LLM_GGUF` | 내장 엔진 모델 파일 | 자동 찾기 |
| `N2MD_LLM_THREADS` | 내장 엔진 CPU 스레드 | 논리 코어의 절반, 최대 8 |
| `N2MD_LLM_GPU_LAYERS` | GPU 에 올릴 층 수. `0` 이면 CPU 만 | 999(전부), 내장 그래픽만 있으면 0 |
| `N2MD_TESSERACT` | tesseract 실행 파일 | Windows 기본 설치 경로, `PATH` |
| `N2MD_OCR_LANG` | OCR 언어 (`jpn+eng` 꼴) | `kor+eng` 중 설치된 것 |
| `N2MD_WAYLAND` | `1` 이면 Wayland 로 띄움. 끌어 놓기 안 됨 | 끔 |

시험·개발용 변수는 [testing.md](testing.md).

## 문제 해결

| 증상 | 까닭과 할 일 |
|---|---|
| Windows 에서 0.2.0 이 시작하지 않음 (`0xC0000135`, `VCRUNTIME140.dll` 없음) | Visual C++ 런타임이 없는 PC 에서 생긴다. [Visual C++ 재배포 패키지](https://aka.ms/vs/17/release/vc_redist.x64.exe)를 설치하거나 0.2.0 뒤 판을 쓴다 |
| 엔진 목록에 "내장 엔진"이 없음 | 0.2.0 GUI 의 결함이고 그 뒤 판에서 고쳤다. 0.2.0 에서는 CLI `--model embedded` 를 쓴다 |
| "내장 엔진의 모델 파일이 없다" | "모델 받기"를 누르거나 `n2md model-download` 를 실행한다 |
| "로컬 LLM 서버에 연결하지 못했다" | 서버를 켜고 주소를 확인하거나 엔진을 "내장 엔진"으로 바꾼다 |
| 변환 완료에 "경고 N건" | 로그에 까닭이 있다. 다듬기 경고면 해당 부분은 원문 그대로다 |
| 내장 엔진이 매우 느림 | `N2MD_LLM_THREADS` 를 논리 코어 전부로 두면 크게 느려진다. 비워 두거나 물리 코어 수로 한다. 내장 그래픽만 있으면 `N2MD_LLM_GPU_LAYERS=0` 을 써 본다. GPU 의 첫 실행은 셰이더 준비로 몇 분 걸릴 수 있다 |
| 이미지나 스캔 PDF 에 설치 안내만 나옴 | [OCR](#ocr) 대로 Tesseract 를 설치하고 앱을 다시 켠다 |
| OCR 한글이 깨지거나 영어로 읽힘 | 한국어 언어팩을 설치한다 |
| AppImage 가 실행되지 않고 FUSE 오류가 남 | `install-appimage.sh` 로 설치하면 풀어서 실행한다. 직접 실행할 때는 `APPIMAGE_EXTRACT_AND_RUN=1` 을 붙인다 |
| Linux 화면의 한글이 네모나 자모로 보임 | Noto Sans CJK KR 이나 나눔고딕을 설치한다 (`fonts-noto-cjk`, `google-noto-sans-cjk-fonts`) |
| Wayland 에서 끌어 놓기가 안 됨 | `N2MD_WAYLAND` 를 지운다. Xwayland 가 있어야 한다 |
| OpenRouter "HTTP 401", "HTTP 402" | 401 은 키, 402 는 잔액 문제다 |

해결되지 않으면 [이슈](https://github.com/from104/n2md/issues)에 버전, 운영체제, 로그를 적는다. 로그에 문서 경로가 들어가므로 올리기 전에 확인한다.
