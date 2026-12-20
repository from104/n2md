# n2md Rust 판 (2단계: Rust 변환기)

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
| .pdf .png .jpg .jpeg .tiff .bmp | Python 브리지 (`main.py` 하위 프로세스, OCR 포함) | |

- Rust 변환기가 실패하면 Python 브리지로 다시 시도한다. `N2MD_NO_FALLBACK=1` 이면 하지 않는다.
- `--model`(LLM 다듬기)을 주면 확장자와 관계없이 Python 브리지로 보낸다.
- `.txt` 는 Rust 판에서만 변환된다 (Python 판 미지원). GUI 확장자 목록에는 넣지 않았다.
- Python 판 출력과 비교: `N2MD_PYTHON=../.venv/bin/python cargo run --release -p n2md-core --example compare -- <출력 폴더> <파일...>`

| 환경변수 | 뜻 | 기본값 |
|---|---|---|
| `N2MD_PYTHON` | 변환용 Python 실행 파일 | 저장소의 `venv`, `.venv`, `python3`, `python` 중 `import typer, converters` 가 되는 첫 번째 |
| `N2MD_PY_ROOT` | `main.py` 가 있는 폴더 | 실행 파일 위치·현재 폴더에서 위로 찾음 |

저장소의 `venv/` 는 시스템 Python 이 3.12 → 3.14 로 바뀌어 깨져 있다. 브리지는 `.venv/`(python3.14, `requirements.txt`)를 쓴다.

## 빌드·실행

```bash
cd rust
cargo build --release
target/release/n2md-gui [파일·폴더 ...]
target/release/n2md convert 문서.hwpx --output 결과.md
```

릴리스 바이너리: GUI 21MB, CLI 0.9MB (리눅스 x86_64, strip + thin LTO). 첫 빌드는 의존성 포함 수 분이 걸린다.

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
