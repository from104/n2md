# n2md Rust 판 (3단계: Python 없이 전 형식 변환)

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

- `--model` 을 주면 변환 뒤 Gemini 로 다듬는다. 키는 `GEMINI_API_KEY` 환경변수에서만 읽는다. 키가 없거나 호출이 실패하면 경고를 내고 원문을 저장한다. Python 판 기본 모델 `gemini-1.5-flash` 는 서비스가 끝나 기본값을 `gemini-2.5-flash` 로 둔다(빈 `--model` 은 다듬지 않음, Python 판과 같음).
- OCR 은 libtesseract 링크(leptess) 대신 실행 파일 호출을 쓴다. leptess 는 Windows 에서 tesseract·leptonica 를 vcpkg 로 빌드해 DLL 을 함께 배포해야 한다. 실행 파일 호출은 UB Mannheim 설치판만 있으면 되고(`C:\Program Files\Tesseract-OCR` 자동 탐색, `N2MD_TESSERACT` 로 지정 가능), 없어도 n2md 는 뜨며 Python 판과 같은 설치 안내를 결과에 쓴다. `~/tessdata` 에 언어 팩이 있으면 `TESSDATA_PREFIX` 로 쓴다.
- Python 브리지는 기본 경로에서 뺐다. `N2MD_PY_FALLBACK=1` 이면 Rust 변환이 실패할 때만 `main.py` 로 다시 시도한다.
- `.txt` 는 Rust 판에서만 변환된다 (Python 판 미지원). GUI 확장자 목록에는 넣지 않았다.
- Python 판 출력과 비교: `N2MD_PYTHON=../.venv/bin/python cargo run --release -p n2md-core --example compare -- <출력 폴더> <파일...>`

| 환경변수 | 뜻 | 기본값 |
|---|---|---|
| `N2MD_PY_FALLBACK` | `1` 이면 Rust 변환 실패 시 Python 브리지로 다시 시도 | 끔 |
| `N2MD_TESSERACT` | tesseract 실행 파일 | PATH, Windows 기본 설치 경로 |
| `GEMINI_API_KEY` | `--model` 다듬기용 키 | 없음 |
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

배포용은 `cargo build --profile dist` (opt-level s, fat LTO, codegen-units 1) 로 만들고 결과는 `target/dist/` 에 생긴다.

| 프로필 (리눅스 x86_64, strip) | CLI | GUI | 빌드 | 116쪽 PDF / HWP 예제 변환 |
|---|---|---|---|---|
| release (opt 3, thin LTO) | 34.2MB | 52.7MB | 약 2분 | 0.25초 / 0.76초 |
| release + fat LTO, cgu 1 | 30.2MB | 44.7MB | 약 14분 | 0.25초 / 0.95초 |
| **dist** (opt s, fat LTO, cgu 1) | 23.7MB | 35.5MB | 약 11분 | 0.21~0.32초 / 0.74~1.2초 |
| opt z, fat LTO, cgu 1 | 22.3MB | 33.3MB | 약 9분 | 0.24초 / 1.75초 |

크기 대부분은 rhwp 다(rhwp 단독 시험 바이너리 24MB). rhwp 는 이미 `default-features = false` 이고 더 끌 기능이 없다.

## 파일 드롭

winit 의 `WindowEvent::DroppedFile` 을 `slint::winit_030::WinitWindowAccessor::on_winit_window_event` 로 받는다. winit 0.30 은 Wayland 드롭을 구현하지 않았으므로, 리눅스 Wayland 세션에서는 시작할 때 `WAYLAND_DISPLAY` 를 지워 X11(Xwayland) 로 띄운다. `N2MD_WAYLAND=1` 이면 Wayland 그대로 띄우고 상태바에 "드래그 앤 드롭 미지원" 을 표시한다.

- 단일 파일 페이지: 드롭한 파일을 목록에 추가
- 폴더 일괄 페이지: 폴더는 그대로, 파일은 상위 폴더로 추가

## 검증용 환경변수 (GUI)

`N2MD_THEME=dark|light`, `N2MD_PAGE=1`, `N2MD_SUBFOLDERS=1`, `N2MD_AUTOSTART=single|folder`, `N2MD_DEBUG=1`

## Qt 판과 다른 점

- 메시지 상자 대신 상태바(경고색)에 안내를 표시한다.
- 경로 툴팁이 없다(줄인 경로만 표시).
- 아이콘은 이모지 대신 도형으로 그린다.
- 폴더 파일 수는 확장자 선택·하위 폴더 체크를 바꿀 때도 다시 센다. 확장자 비교는 대소문자를 가리지 않는다(Qt 판의 하위 폴더 검색은 소문자만 찾았다).
- 라이트 테마 색을 따로 둔다(Qt 판은 다크 색만 있었다).
