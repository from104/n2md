# CLAUDE.md — n2md

## 프로젝트 개요

**n2md (Nothing to Markdown)**: HWP·HWPX·PDF·DOCX·PPTX·XLSX·XLS·CSV·EPUB·HTML·ODT·RTF·TXT·이미지·URL 을 Markdown 으로 바꾸는 도구.
주 개발 대상은 `rust/` 의 Rust+Slint 판이다. 저장소 최상위의 Python 판(`main.py`, `gui_qt.py`, `converters/`)은 레거시로 남겨 두고 새 기능을 넣지 않는다.

## 구조

```
rust/                       Cargo 워크스페이스
  n2md-core/src/lib.rs      Converter trait, get_converter, convert_file, collect_files, ConvertOptions
  n2md-core/src/convert/    hwp, markitdown, odt, rtf, pdf, ocr, llm(다듬기), embedded(내장 엔진·모델 받기)
  n2md-core/src/apikey.rs   API 키 보관(운영체제 보안 저장소)
  n2md-core/src/python.rs   Python 브리지 (N2MD_PY_FALLBACK=1 일 때만)
  n2md-core/examples/compare.rs   Python 판과 결과 비교
  n2md-gui/src/main.rs      GUI 상태·이벤트, ui/app.slint 화면
  n2md-cli/src/main.rs      convert, model-download
  packaging/                AppImage 스크립트, Flatpak, 데스크톱 항목, Slint 라이선스 원문
  COMPARE.md                Python 판 비교, LLM·OCR 실측
docs/                       usage.md(사용 안내), architecture.md, building.md, testing.md, releasing.md, design/, history/, screenshots/
.github/workflows/rust-release.yml   Linux AppImage·Windows zip (GPU 판)
```

자세한 내용은 `docs/architecture.md`.

## 명령

```bash
cd rust
cargo build --release
cargo test
cargo clippy --all-targets        # 경고 0 유지
cargo fmt
target/release/n2md convert <파일> [--output <출력>] [--model embedded|local|gemini-…|openrouter/<ID>|<경로>.gguf]
target/release/n2md-gui
```

배포판은 `--features n2md-gui/embedded-llm-vulkan,n2md-cli/embedded-llm-vulkan` 이고 SPIRV-Headers 가 필요하다(`docs/building.md`).

## 코딩 규칙

- 새 형식: `n2md-core/src/convert/` 에 `Converter` 구현을 두고 `get_converter` 에 확장자를 잇는다. GUI 에서 고를 수 있게 하려면 `SUPPORTED_EXTENSIONS` 에도 넣는다. 통합 테스트(`n2md-core/tests/`)에 형식별 시험을 더한다.
- 의존성은 MIT·Apache 계열 등 허용적 라이선스만 쓴다(AGPL·GPL 금지, MuPDF 금지). 바꾸면 `cargo about generate about.hbs -o THIRD_PARTY_LICENSES.html`.
- 주석·메시지·문서는 한국어, "~다"체 또는 명사형 종결.
- API 키는 환경변수나 화면 입력으로 받는다. 화면에서 받은 키는 운영체제 보안 저장소(`apikey.rs`)에만 두고 설정 파일·로그·오류 문구에 쓰지 않는다.
- 화면을 바꾸면 `docs/screenshots/` 의 해당 스크린샷을 다시 찍는다(`N2MD_PAGE`, `N2MD_AUTOSTART` 로 상태를 만든다, `docs/testing.md`).

## 주의사항

- 다듬기는 낱말을 바꾸지 않는 서식 정리만 한다. 결과 검사(`same_words`, `same_links`)를 약하게 만들지 않는다.
- 내장 엔진 스레드를 논리 코어 전부로 두면 크게 느려진다(기본 절반, 최대 8).
- Linux Wayland 세션은 끌어 놓기 때문에 Xwayland 로 띄운다.
- 저장소의 `venv/` 는 시스템 Python 변경으로 깨져 있고 비교·브리지는 `.venv/` 를 쓴다. 둘 다 지우거나 고치지 않는다.
