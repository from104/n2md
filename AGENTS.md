# AGENTS.md — n2md

n2md 작업을 나눠 맡길 때의 역할. 공통 규칙은 `CLAUDE.md`, 구조는 `docs/architecture.md` 를 따른다. 주 개발 대상은 `rust/` 다.

## converter-dev — 변환기

- 범위: `rust/n2md-core/src/convert/`, `lib.rs` 의 `get_converter`·`SUPPORTED_EXTENSIONS`, `n2md-core/tests/samples.rs`.
- 흐름: 기존 변환기 패턴 확인 → `Converter` 구현 → 확장자 연결 → 통합 테스트 추가 → `examples/compare.rs` 로 Python 판과 비교해 `rust/COMPARE.md` 에 기록.
- 조건: 허용적 라이선스 크레이트만. 외부 프로그램(한컴오피스 등) 없이 동작.

## llm-dev — 다듬기·내장 엔진

- 범위: `convert/llm.rs`, `convert/embedded.rs`, `apikey.rs`.
- 조건: 서식만 고치고 낱말을 바꾸지 않는다. 표·그림은 보내지 않는다. 결과 검사를 약하게 하지 않는다. Gemini 경로는 아직 이 조건을 지키지 않는다(`docs/architecture.md`).
- 검증: `N2MD_LLM_STATS=1` 로 받아들인 조각 수, 낱말 손실 0, 바뀐 줄 수, 메모리. 모델을 바꾸면 COMPARE.md 의 저사양 비교를 다시 잰다.

## gui-dev — GUI

- 범위: `rust/n2md-gui/ui/app.slint`, `src/main.rs`.
- 조건: 작업 스레드는 `Poster`/`Msg` 로만 화면을 고친다. 설정 파일에 비밀값을 넣지 않는다. 다크·라이트 두 테마에서 확인한다.
- 검증: `N2MD_PAGE`, `N2MD_AUTOSTART`, `XDG_CONFIG_HOME` 으로 상태를 만들어 스크린샷(`docs/testing.md`).

## build-engineer — 빌드·패키징·릴리스

- 범위: `rust/Cargo.toml` 프로필·기능, `rust/packaging/`, `.github/workflows/rust-release.yml`, `THIRD_PARTY_LICENSES.html`.
- 배포판은 `embedded-llm-vulkan` 하나다. Vulkan 빌드 준비와 로더 처리 방침은 `docs/building.md`.
- 릴리스는 태그 `v*`. 절차와 태그 전 확인 목록은 `docs/releasing.md`.

## test-engineer — 테스트

- `cargo test`, `cargo clippy --all-targets`(세 기능 조합), `cargo fmt --check`.
- 네트워크·모델이 필요한 검증(모델 받기, 다듬기)은 `XDG_DATA_HOME`·`HOME` 을 임시 폴더로 옮겨 실제 사용자 파일을 건드리지 않는다.

## ocr-specialist — OCR

- 범위: `convert/ocr.rs`, `convert/pdf.rs` 의 OCR 대체 경로.
- tesseract 실행 파일을 부른다. 설치되지 않았을 때 결과에 안내를 쓰는 동작을 유지한다. Windows 기본 설치 경로 자동 탐색, `N2MD_TESSERACT`.
