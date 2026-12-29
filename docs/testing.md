# 테스트·검증

## 단위 테스트와 lint

```bash
cd rust
cargo test                     # 워크스페이스 전체
cargo clippy --all-targets     # 경고 0 을 유지한다
cargo clippy --release -p n2md-core -p n2md-cli -p n2md-gui \
  --features n2md-gui/embedded-llm,n2md-cli/embedded-llm
cargo fmt --check
```

테스트가 다루는 것:

- `n2md-core` 단위 테스트: 확장자 매핑, 이름 충돌 처리(`unique_path`), 경로 줄이기, HWP 쪽 합치기, PDF 목록 복원·글자 적은 쪽 판정, 시트 칸·슬라이드 정리, RTF, LLM 조각 나누기(표·그림 덩어리 제외, 순서 유지)·낱말 검사·변환 전 엔진 확인(닫힌 포트, 응답하는 서버, 없는 모델 파일)·그림 자리표 왕복·코드 울타리 제거, sha256 계산과 모델 상수.
- `n2md-core` 통합 테스트: 형식별 변환(csv, docx, epub, html, hwp·hwpx, 최소 hwpx, odt, pdf, pptx, rtf, 한글 txt, xlsx).
- `n2md-cli`: URL 에서 출력 파일 이름 만들기.

OpenRouter 요청과 응답 처리는 모의 서버로 시험한다. 실제 모델로 다듬기와 모델 받기는 네트워크·모델 파일이 필요해 단위 테스트에 넣지 않았다. 아래 수동 검증으로 확인한다.

## Python 판과 결과 비교

```bash
cd rust
N2MD_PYTHON=../.venv/bin/python \
  cargo run --release -p n2md-core --example compare -- <출력 폴더> <파일...>
```

같은 파일을 두 판으로 변환해 `<이름>.rust.md`, `<이름>.py.md` 와 시간을 남긴다. 지금까지의 결과는 [rust/COMPARE.md](../rust/COMPARE.md).

## LLM 다듬기 측정

- `N2MD_LLM_STATS=1` 이면 문서마다 `llm-stats sent=<보낸 조각> kept=<원문으로 되돌린 조각>` 을 stderr 로 낸다.
- 받아들인 조각 비율, 원문 대비 낱말 손실(0 이어야 한다), 바뀐 줄 수, 최대 메모리를 함께 본다. 모델·양자화 비교 결과는 COMPARE.md 의 "저사양 PC 용 모델 비교"에 있다.
- 내장 엔진 CPU 측정은 `N2MD_LLM_GPU_LAYERS=0 N2MD_LLM_THREADS=4` 로 GPU 판에서도 할 수 있다.
- GPU 없는 환경 흉내: `VK_ICD_FILENAMES=/nonexistent.json VK_DRIVER_FILES=/nonexistent.json`.
- Vulkan 로더 없는 환경 흉내(root 불필요):

  ```bash
  unshare -rm sh -c 'mount --bind /dev/null "$(readlink -f /usr/lib/x86_64-linux-gnu/libvulkan.so.1)"; \
    ./n2md.AppDir/AppRun convert 문서.rtf --output out.md --model embedded'
  ```

## 모델 받기 검증

실제 저장 위치를 건드리지 않도록 받는 곳을 옮겨서 시험한다.

```bash
XDG_DATA_HOME=/tmp/n2md-dl HOME=/tmp/n2md-dl timeout 25 n2md model-download --yes   # 중간에 끊기
XDG_DATA_HOME=/tmp/n2md-dl HOME=/tmp/n2md-dl n2md model-download --yes              # 이어받기 → sha256 확인
XDG_DATA_HOME=/tmp/n2md-dl HOME=/tmp/n2md-dl n2md model-download --yes              # "이미 있음"
```

`HOME` 도 옮기는 것은 LM Studio 폴더의 같은 모델을 "이미 있음"으로 찾지 않게 하려는 것이다.

## 변환 전 엔진 확인 검증

```bash
XDG_CONFIG_HOME=/tmp/n2md-cfg XDG_DATA_HOME=/tmp/n2md-dl HOME=/tmp/n2md-dl \
  N2MD_AUTOSTART=single n2md-gui 문서.txt
```

설정 파일의 `llm.enabled` 를 `true` 로 두고 띄우면 모델이 없다는 안내와 "다듬지 않고 변환" 단추가 나오고 변환은 시작하지 않아야 한다. `backend` 를 `local` 로 바꾸면 서버 연결 안내가 나온다.

## GUI 검증용 환경변수

| 이름 | 뜻 |
|---|---|
| `N2MD_THEME=dark\|light` | 테마 강제 |
| `N2MD_PAGE=1\|2` | 시작 페이지 (1 폴더 일괄, 2 정보) |
| `N2MD_SUBFOLDERS=1` | 하위 폴더 포함 켜기 |
| `N2MD_AUTOSTART=single\|folder` | 인자로 준 파일·폴더를 넣고 바로 변환 |
| `N2MD_AUTOSTART=model-ask\|model-get` | 모델 받기 확인 화면 띄우기, 바로 받기 |
| `N2MD_LOG=1` | 로그 서랍을 연 채로 시작 |
| `N2MD_EXTS=1` | 확장자 고르기 팝업을 연 채로 시작 |
| `N2MD_DEBUG=1` | 끌어 놓기 이벤트와 결과 열기 경로를 stderr 로 출력 |
| `N2MD_GEMINI_BASE` | Gemini 주소를 모의 서버로 바꿈 |
| `XDG_CONFIG_HOME` | 설정 파일 위치를 옮겨 실제 설정을 건드리지 않음 |

Xwayland 창은 `xdotool` 로 마우스를 옮길 수 없는 경우가 있어 클릭 대신 위 변수로 상태를 만든다. 화면은 `import -window <창 id>` 로 찍는다. Xvfb 에서는 `xdotool` 클릭이 동작한다. 결과 열기는 `PATH` 앞에 인자만 기록하는 가짜 `xdg-open` 을 두고 시험한다.

## 키 보관 시험

```bash
cargo test -p n2md-core --lib -- --ignored key_store   # 실제 보안 저장소에 시험 항목을 넣고 읽고 지운다
```

기본 `cargo test` 에서는 건너뛴다. `DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent` 를 붙이면 저장소가 없는 상태가 되고 `Session` 이 나오며 실패하는 것이 정상이다.

## 실기 시험

릴리스 전에 배포 파일을 깨끗한 환경에서 띄운다. 확인 목록은 [releasing.md](releasing.md#태그-전-확인).

| 환경 | 드러나는 것 |
|---|---|
| 새로 설치한 Windows 11 가상 머신 | VC++ 런타임·Vulkan 로더 없음, Tesseract 없음 |
| Docker Fedora + Xvfb | `libxkbcommon-x11` 없음, 자모만 있는 글꼴(Droid Sans Fallback)이 먼저 뽑힘 |
| Docker Ubuntu·Debian + Xvfb | X11 보조 라이브러리와 Secret Service 없음 |

- 속도는 CI 가 만든 Windows 판으로만 잰다. 리눅스에서 교차 빌드한 판은 llama.cpp 에 AVX2 가 빠져 몇 배 느리다.
- 가짜 API 키로 시험할 때는 외부 접속을 막는다(`docker run --network none`, Windows 방화벽 규칙).
- 창 너비 660 에서도 단추가 창 밖으로 나가지 않는지 본다.

2026-12-29 에 세 배포판과 Windows 가상 머신에서 시험해 결함 9건을 고쳤다. 고친 내용은 [CHANGELOG](../CHANGELOG.md), 남은 확인은 [releasing.md](releasing.md#다음-판에서-아직-확인하지-않은-것).

## 스크린샷

`docs/screenshots/` 의 `rust-*.png` 는 라이트 테마, 기본 창 크기, `SLINT_SCALE_FACTOR=2` 로 Xvfb 에서 찍는다. 글꼴은 Noto Sans CJK KR 을 쓴다. 실제 사용자 경로가 보이지 않게 `HOME` 과 문서 폴더를 `/tmp` 아래에 둔다. `rust-dnd-x11.png`, `compare-*.png`, `slint-prototype.png` 는 개발 기록이라 다시 찍지 않는다.

## Python 판 테스트 (레거시)

```bash
python -m pytest tests/ -v
```
