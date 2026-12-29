# n2md — Nothing to Markdown

HWP·HWPX·PDF·Office·전자책·웹 문서와 이미지를 Markdown 으로 바꾸는 도구. Rust 와 Slint 로 만든 GUI(`n2md-gui`)와 CLI(`n2md`)를 제공한다. 한컴오피스와 Python 없이 동작한다. 원하면 LLM 으로 결과의 Markdown 서식을 다듬는다. 내장 엔진을 쓰면 문서가 PC 밖으로 나가지 않는다.

![변환이 끝난 목록](docs/screenshots/rust-reconvert.png)

## 지원 형식

| 형식 | 확장자 | 방식 |
|---|---|---|
| 한글 | `.hwp` `.hwpx` | rhwp 로 직접 파싱. 쪽마다 되풀이되는 머리글·쪽 번호 제거 |
| PDF | `.pdf` | unpdf 로 글자 추출. 글자가 거의 없는 쪽은 OCR. 안의 그림은 `<이름>_images/` 로 저장하고 링크 |
| Office | `.docx` `.pptx` `.xlsx` `.xls` `.csv` | markitdown-core |
| 전자책·웹 | `.epub` `.html` `.htm`, URL(CLI) | markitdown-core |
| 오픈문서·RTF | `.odt` `.rtf` | 자체 파서 |
| 이미지 | `.png` `.jpg` `.jpeg` `.tiff` `.bmp` | Tesseract OCR (따로 설치) |
| 텍스트 | `.txt` | markitdown-core |

`.tiff`·`.bmp`·`.txt` 는 폴더 일괄 변환 대상에서 빠진다. 형식별 품질과 Python 판 비교는 [rust/COMPARE.md](rust/COMPARE.md).

## 설치

[GitHub 릴리스](https://github.com/from104/n2md/releases)에서 받는다. 아래는 설치 방법이고 갱신, 제거, 파일 확인은 [사용 안내](docs/usage.md#설치갱신제거)에 있다.

| 대상 | 파일 | 설치 |
|---|---|---|
| Windows x64 | `n2md-<버전>-x64.msi` | 실행하면 시작 메뉴와 `n2md` 명령이 등록된다. 관리자 권한 필요 |
| Linux x86_64 | `n2md-<버전>-x86_64.AppImage`, `install-appimage.sh` | 같은 폴더에 받아 `sh install-appimage.sh`. 관리자 권한 불필요. AppImage 를 바로 실행해도 된다 |

### 시스템 요구사항

| 용도 | 최소 | 비고 |
|---|---|---|
| 변환 | x86_64 Linux(glibc 2.35 이상) 또는 Windows 10 이상 | Linux GUI 는 X11 또는 Xwayland 필요 |
| 내장 엔진 다듬기 | RAM 4GB, 4코어, 디스크 2.6GB | 모델이 메모리를 2.7~3.1GB 쓴다. 4스레드 CPU 로 시험 문서 8개 67초 |
| GPU 가속 (선택) | Vulkan 1.2 이상 GPU 와 드라이버 | 같은 문서 8개 22~24초(RTX 5060 Ti). 없으면 CPU 로 돈다 |

## 사용법

GUI: 파일이나 폴더를 창에 끌어 놓고 "변환 시작"을 누른다. 결과는 원본 옆에 `<이름>.md` 로 저장된다. 같은 이름이 있으면 번호를 붙인다.

CLI:

```bash
n2md convert 문서.hwpx --output 결과.md
```

단추와 옵션, 저장 규칙, 환경변수, 문제 해결은 [docs/usage.md](docs/usage.md).

## LLM 다듬기 (선택)

제목, 목록, 문단 같은 Markdown 서식을 고친다. 기본은 꺼져 있다.

| 엔진 | 문서가 나가는 곳 | 원문 검사 |
|---|---|---|
| 내장 엔진 (llama.cpp, Gemma 4 E2B) | 없음 | 있음 |
| 로컬 서버 (Ollama, LM Studio 등) | 지정한 서버 | 있음 |
| OpenRouter | OpenRouter 와 모델 제공자 | 있음 |
| Gemini | Google | 없음 |

원문 검사가 있는 엔진은 표와 그림을 보내지 않는다. 결과의 낱말이나 순서가 원문과 다르면 그 부분은 원문을 쓴다. Gemini 는 문서 전체를 보내고 답을 그대로 쓰므로 문장이 바뀔 수 있다.

내장 엔진 모델(2.54GB)은 앱의 "모델 받기"나 `n2md model-download` 로 처음 한 번 받는다. 엔진별 설정은 [사용 안내의 LLM 다듬기](docs/usage.md#llm-다듬기).

![LLM 다듬기, 내장 엔진](docs/screenshots/rust-llm-embedded.png)

## OCR (선택)

이미지와 스캔 PDF 에는 Tesseract 와 한국어 언어팩이 필요하다. 없어도 나머지 형식은 변환된다. 설치 방법은 [사용 안내의 OCR](docs/usage.md#ocr).

## 알려진 제한

- Windows 판은 Windows 11 가상 머신(GPU 없음)에서 시험했다. 내장 그래픽 PC 한 대에서는 이전 시험판만 돌려 보았다. 외장 GPU 가 있는 Windows PC 에서는 시험하지 않았다.
- Linux 판의 GPU 가속은 RTX 5060 Ti 한 대에서만 쟀다.
- 내장 그래픽만 있는 PC 에서 CPU 를 자동으로 고르는 동작은 실제 PC 에서 확인하지 않았다. `N2MD_LLM_GPU_LAYERS=0` 으로 직접 정할 수 있다.
- OpenRouter 는 모델 ID 를 목록과 대조하고 모의 서버로 시험했다. 실제 서비스 호출은 아직 확인하지 않았다.
- 로컬 서버는 LM Studio 로 시험했다. Ollama 로는 시험하지 않았다.
- Linux Wayland 세션에서는 끌어 놓기를 받으려고 X11(Xwayland)로 띄운다.
- 다듬기는 표 서식을 고치지 않는다(Gemini 제외).
- 내장 엔진은 GPU 의 첫 실행에서 셰이더를 준비하느라 몇 분 걸릴 수 있다.
- macOS 판은 없다. Flatpak 은 매니페스트만 있고 빌드를 시험하지 않았다.

## 라이선스

n2md 는 [MIT 라이선스](LICENSE)다. 함께 배포하는 구성 요소:

- Slint: Royalty-free Desktop, Mobile, and Web Applications License 2.0([원문](rust/packaging/LICENSE-Slint-Royalty-free-2.0.md)).
- 크레이트 라이선스 목록: [rust/THIRD_PARTY_LICENSES.html](rust/THIRD_PARTY_LICENSES.html). rhwp 의 JPEG 코드는 IJG 조건을 따른다(this software is based in part on the work of the Independent JPEG Group).
- 내장 엔진: llama.cpp (MIT). Windows 판의 `vulkan-1.dll`: Khronos Vulkan 로더(Apache-2.0).

따로 받거나 설치하는 것: 다듬기 모델 Google Gemma 4 E2B(Apache-2.0, [Gemma 4 이용 약관](https://ai.google.dev/gemma/docs/gemma_4_license)), Tesseract(Apache-2.0).

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

## 문서

| 문서 | 내용 |
|---|---|
| [docs/usage.md](docs/usage.md) | 설치, GUI·CLI, 다듬기, OCR, 환경변수, 문제 해결 |
| [CHANGELOG.md](CHANGELOG.md) | 변경 이력 |
| [docs/architecture.md](docs/architecture.md) | 크레이트 구조, 변환기, 다듬기 내부 |
| [docs/building.md](docs/building.md) | 빌드, 기능 플래그, Vulkan, 패키징 |
| [docs/testing.md](docs/testing.md) | 자동 시험, 수동 검증, 실기 시험 |
| [docs/releasing.md](docs/releasing.md) | 릴리스 절차와 태그 전 확인 목록 |
| [rust/COMPARE.md](rust/COMPARE.md) | Python 판과의 비교, LLM·OCR 실측 |
| [docs/design/system/README.md](docs/design/system/README.md) | 화면 디자인 규칙 |
| [docs/history/](docs/history/) | GUI 프레임워크 조사, Slint 시제품 기록 |

## 레거시: Python 판

0.1.0 은 Python(customtkinter·PySide6 GUI, Typer CLI)이었고 코드가 저장소에 남아 있다. 새 기능은 Rust 판에만 넣는다. Python 판은 PyMuPDF·EbookLib 등 AGPL 의존성을 쓴다. Rust 판은 쓰지 않는다.

```bash
pip install -r requirements.txt
```

```bash
python main.py convert <파일> [--output <출력>] [--model <모델>]
```
