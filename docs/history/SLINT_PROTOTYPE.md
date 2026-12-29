# Slint GUI 시제품 (1단계) 확인 기록

2026-12-20, gofu (Ubuntu, GNOME Wayland, HiDPI 2x), Python 3.14.4, slint 1.19.1b1, PyInstaller 6.22.3.

시제품 화면은 [slint-prototype.png](../screenshots/slint-prototype.png), 이후 PySide6 판과 Rust 판을 견준 화면은 [단일 파일](../screenshots/compare-qt-rust-single.png)과 [폴더 일괄](../screenshots/compare-qt-rust-folder.png).

## 파일

| 파일 | 내용 |
|---|---|
| `gui_slint.py` | 진입점. 콜백, 변환 스레드, 파일 대화상자, 테마 감지 |
| `ui/main.slint` | 사이드바, 단일 파일 변환 페이지, 진행 로그, 상태바 |
| `n2md-slint.spec` | PyInstaller 단일 실행 파일 spec |
| `requirements-slint.txt` | requirements.txt 에서 PySide6·pytest 를 빼고 slint·pyinstaller 를 더한 목록 |

변환 로직(`converters/`, `main.get_converter`)은 그대로 쓴다.

## 실행

```bash
uv venv -p python3.14 venv-slint
uv pip install --python venv-slint/bin/python -r requirements-slint.txt
venv-slint/bin/python gui_slint.py [파일 ...]
venv-slint/bin/pyinstaller --noconfirm n2md-slint.spec   # dist/n2md-slint
```

명령행 인자로 넘긴 파일은 목록에 바로 들어간다. 검증용 환경변수:
`N2MD_AUTOCONVERT=1`(시작 직후 변환), `N2MD_SNAPSHOT=경로.png`, `N2MD_SNAPSHOT_DELAY=초`(창을 PNG 로 저장하고 종료).

## 확인 결과

| 항목 | 결과 | 근거 |
|---|---|---|
| a) OS 파일 매니저 드래그앤드롭 | Python: 실패. Rust: X11 성공, Wayland 실패 | 아래 「드래그앤드롭 시험」 참고 |
| b) 한글 텍스트·경로 | 성공 | `한글 폴더/문서 모음/한글 문서.hwpx` 등 한글 경로를 읽고 쓰기 정상. UI 한글 렌더링 정상(Noto Sans KR) |
| c) 샘플 변환 | 성공 4/4 | hwpx 2개, docx, pdf. 변환은 백그라운드 스레드, 결과는 `invoke_from_event_loop` 로 UI 에 반영 |
| d) PyInstaller 단일 실행 파일 | 성공 | `dist/n2md-slint` 115MB. `slint.abi3.so` 와 `ui/main.slint` 포함. 실행 파일로 한글 경로 3개 변환 확인 |
| e) 스크린샷 | 성공 | `Window.take_snapshot()` 으로 저장 |

## 드래그앤드롭 시험

ydotool(uinput, 실제 커널 입력)로 GTK3 드래그 소스에서 한글 경로 파일 URI 를 끌어다 놓았다. 같은 위치·크기의 GTK3 드롭 대상 창을 대조군으로 두었다. `N2MD_DEBUG=1` 이면 `DropArea` 진입(`drag-entered`)과 드롭(`dropped`)이 stderr 에 찍힌다.

| 경로 | GTK 대조군 | Slint 앱 |
|---|---|---|
| X11 소스 → X11 대상 (Xwayland, `WAYLAND_DISPLAY=`) | 수신 성공 | DropArea 이벤트 없음. 소스는 `text/uri-list` 를 내줬다 = winit 은 드롭을 받아 데이터를 가져갔지만 Slint 가 DropArea 로 넘기지 않음 |
| Wayland 소스 → Wayland 대상 | 수신 성공 | DropArea 이벤트 없음. 데이터 요청도 없음 |

- slint 1.19.1b1 Python 휠에는 winit 백엔드만 있고 Qt 백엔드는 빌드돼 있지 않다(`SLINT_BACKEND=qt` 불가).
- xdotool(XTest)로는 Xwayland 안에서도 드래그가 시작되지 않는다. 자동 시험에는 ydotool 이 필요하다.
- Slint 1.17 발표문: 외부 앱과의 드래그앤드롭은 winit 쪽 작업이 끝나야 한다.
- Rust 로 만들면 Slint 의 winit 접근 API(`slint::winit_030` 의 창 이벤트 가로채기)로 `WindowEvent::DroppedFile` 을 직접 받을 여지가 있다. Python 바인딩에는 그런 통로가 없다(미검증).

### Rust 확인 (rust-dnd-test/)

- slint 1.19.1 Rust 는 winit 0.30.13 을 쓰고, `on_winit_window_event` 로 `DroppedFile` 을 받을 수 있게 빌드된다(앱 작성·빌드 완료).
- winit 0.30.13 소스상 `DroppedFile` 은 X11·Windows·macOS 에서만 나온다. Wayland 백엔드에는 드래그앤드롭이 없다.
- Python 판 X11 시험에서 winit 이 실제로 `text/uri-list` 를 가져간 것과 합치면, Rust 판은 X11·Windows 에서 드롭을 받을 가능성이 높다. Wayland 네이티브에서는 받지 못한다.
- 실측(2026-12-20, ydotool + GTK3 소스, 한글 경로 `한글 폴더/문서 모음/한글 문서.hwpx`):

| 실행 방식 | 결과 |
|---|---|
| X11 (Xwayland, `WAYLAND_DISPLAY=`) | 성공. `HoveredFile` → `DroppedFile` 순서로 한글 경로가 그대로 들어옴 (`docs/screenshots/rust-dnd-x11.png`) |
| Wayland 네이티브 | 실패. 이벤트 0건, 소스에 데이터 요청도 없음 (winit 0.30 Wayland 미구현과 일치) |

- 결론: Rust+Slint 로 재작성하면 리눅스에서는 X11 백엔드로 띄워 드롭을 받는다. Windows 는 winit OLE drop handler 로 지원되며 실측은 남았다.

## 발견한 문제와 대응

- **스레드와 GC**: slint 의 `PyStruct` 는 만든 스레드에서만 해제돼야 한다(pyo3 unsendable). 변환 워커 스레드에서 순환 GC 가 돌면 `PyStruct is unsendable, but sent to another thread` 패닉으로 프로세스가 죽는다. 변환 중에는 `gc.disable()`, 끝나면 이벤트 루프 스레드에서 `gc.enable(); gc.collect()` 로 막았다. 워커 스레드에서는 slint 객체를 만지지 않고 `ui_call()`(= `invoke_from_event_loop`)만 쓴다.
- `if` 블록 안 요소는 바깥 함수에서 id 로 접근할 수 없다. 로그 자동 스크롤은 `log-tick` 속성과 `changed` 핸들러로 처리했다.
- `Palette.color-scheme` 는 속성 바인딩이 안 되고 함수에서 대입해야 한다(`apply-theme()`).
- 파일 대화상자는 Slint 에 없다. 리눅스는 zenity → kdialog → tkinter, 그 밖은 tkinter 를 별도 스레드에서 띄운다.
- 기존 `venv/` 는 시스템 python 이 3.12 → 3.14 로 바뀌면서 깨져 있다(의존성이 lib/python3.12 에만 있음).
- 컴파일 시 "No edition is set" 경고가 나온다. `slint-project.json` 에 edition 1.19 를 지정하면 사라진다(미적용).

## 남은 일

- 폴더 일괄 변환 페이지 이식
- 외부 파일 드롭 대안: 명령행 인자/"연결 프로그램"(.desktop `%F`, Windows 탐색기 "보내기"), 클립보드 붙여넣기(파일 매니저 복사 → Ctrl+V), 또는 Rust 에서 winit 이벤트 직접 처리
- 진행 막대 색이 Fluent 스타일 기본 강조색(분홍)이라 Theme.accent 와 맞지 않는다

## Windows 에서 확인할 점

- slint 휠(abi3) 설치와 Python 3.12+ 요구
- 탐색기 드래그앤드롭(winit Windows 백엔드는 `DroppedFile` 을 내지만 Slint `DropArea` 로 전달되는지)
- tkinter 파일 대화상자를 보조 스레드에서 띄울 때 창 앞쪽 표시·포커스
- 다크 테마 감지(레지스트리 `AppsUseLightTheme`)와 Malgun Gothic 대체 글꼴
- PyInstaller exe 에 `slint.abi3.pyd`·`ui/main.slint` 포함, `console=False` 동작
- 한글 사용자명 경로(`C:\Users\홍길동\...`)

## 2단계(Rust 재작성) 참고

- HWP/HWPX: `rhwp` 크레이트를 참고·사용 후보로 둔다(기현님 지시, 2026-12-20). 0.9.2 기준 MIT, Rust 1.93.1 이상, HWP/HWPX 문서 엔진(Rust·WASM·CLI). 저장소 github.com/edwardkim/rhwp.
  - 기본 기능에 `wasm-api`·`pdf-import`(pdf_oxide 등)가 켜져 있다. 데스크톱 앱에서는 `default-features = false` 로 필요한 기능만 켤지 확인이 필요하다.
  - 현재 Python 판 `converters/hwp.py`(olefile+zlib 직접 파싱)·`hwpx.py` 출력과 같은 샘플로 비교해 Markdown 변환 품질을 판정한다.
