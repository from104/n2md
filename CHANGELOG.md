# 변경 이력

주요 변경 사항 기록. 형식은 Keep a Changelog, 버전은 Semantic Versioning 을 따른다.

## [Unreleased]

## [0.3.0] 2026-12-30

0.2.0 의 시작·표시 결함을 고치고 결과 열기, 다시 변환, OpenRouter 다듬기를 더한 판.

갱신할 때 알아둘 점:

- 설정과 받은 모델은 그대로 쓴다. 다듬기가 꺼져 있고 서버 설정이 기본값 그대로면 기본 엔진이 로컬 서버에서 내장 엔진으로 바뀐다.
- Google API 키로 직접 연결하던 엔진이 없어졌다. 이 엔진을 골라 둔 설정은 내장 엔진으로 바뀐다. Google 모델은 OpenRouter 의 Helium 으로 쓴다.
- OpenRouter 는 문서 내용을 외부로 보낸다. 자세한 내용은 [사용 안내](https://github.com/from104/n2md/blob/main/docs/usage.md#llm-다듬기).

### 추가

- 결과 열기: 끝난 줄에 "열기"(결과 파일)와 "폴더"(저장 폴더) 추가. 줄을 눌러도 열림
- 다시 변환: 줄마다, 또는 목록 전체를 지금 설정으로 다시 변환. 이전 결과는 덮어쓰지 않음. 끝난 파일을 다시 넣으면 대기로 되돌림
- LLM 다듬기 엔진에 OpenRouter 추가: Haiku·Luna·Helium·GLM·DeepSeek 선택 또는 모델 ID 직접 입력. CLI 는 `--model openrouter/<모델 ID>`
- OpenRouter 키를 화면에서 넣어 운영체제 보안 저장소(Windows 자격 증명 관리자, Linux Secret Service)에 보관. `OPENROUTER_API_KEY` 환경변수도 지원
- 변환 전 다듬기 엔진 확인: 모델·서버·API 키가 없으면 까닭을 보이고 멈춤. "다듬지 않고 변환"으로 이어 갈 수 있음
- 다듬는 중 답을 받지 못한 조각 수와 까닭을 낱말이 바뀐 조각과 따로 표시
- MIT 라이선스 전문(`LICENSE`), 사용 안내(`docs/usage.md`), 릴리스 절차(`docs/releasing.md`)

### 변경

- 다듬기 기본 엔진을 로컬 서버에서 내장 엔진으로 변경
- 내장 엔진·로컬 서버의 다듬기가 앞뒤 맥락을 보고 제목·목록·문단을 정리. 낱말의 순서까지 검사
- 내장 그래픽만 있는 PC 에서는 내장 엔진을 CPU 로 실행. UHD 630 PC 에서 둘을 비교했을 때 같은 글이 GPU 120초, CPU 82초. `N2MD_LLM_GPU_LAYERS` 로 바꿀 수 있음

### 제거

- LLM 다듬기의 Google API 직접 연결 엔진. 문서 전체를 보내고 낱말 검사를 거치지 않던 경로

### 수정

시작과 표시:

- Visual C++ 재배포 패키지가 없는 Windows 에서 GUI 와 CLI 가 시작되지 않던 문제 해결
- `libxkbcommon-x11` 이 없는 배포판(Fedora 등)에서 AppImage GUI 가 시작하자마자 죽던 문제 해결
- Noto Sans KR 이 없는 Linux 에서 받침 없는 한글이 자모로 풀려 보이던 문제 해결
- Windows 에서 지우기 단추, 실패 표시, "로그" 옆 화살표가 x 든 상자로 나오던 문제 해결
- 다듬기 옵션을 펼치면 변환 단추가 창 밖으로 밀리던 문제 해결
- 좁은 창에서 폴더 화면의 확장자 "변경"이 카드 밖으로 넘치던 문제 해결
- 모델 받기 확인 안내 글의 첫 줄과 마지막 줄이 잘리던 문제 해결

다듬기와 변환:

- 배포판 GUI 의 엔진 목록에 "내장 엔진"이 나오지 않고 저장된 내장 엔진 설정이 로컬 서버로 바뀌던 문제 해결
- 다듬기가 모두 실패하거나 OCR 이 없어 글자를 읽지 못해도 성공으로만 보이던 문제 해결. 완료 문구에 경고 수 표시
- 변환하지 않고 창을 닫으면 엔진·모델 선택이 저장되지 않던 문제 해결
- 내장 엔진을 골랐는데 모델이 없으면 LLM 다듬기 행에 "모델 없음" 표시
- 모델을 이어받을 때 속도가 부풀려 보이던 문제 해결
- 명령행에 상대 경로로 준 파일을 다시 끌어 놓으면 목록에 두 줄로 들어가던 문제 해결

## [0.2.0] 2026-12-21

Rust+Slint 로 다시 만든 첫 배포판. 코드는 `rust/` 에 있고 0.1.0 의 Python 판은 레거시로 남긴다.
배포 파일: Linux AppImage(`n2md-0.2.0-x86_64.AppImage`), Windows 설치 파일(`n2md-0.2.0-x64.msi`: 시작 메뉴 등록, 설치 폴더를 PATH 에 추가). 둘 다 GPU(Vulkan) 내장 엔진판이고 GPU 가 없으면 CPU 로 돈다.

### 추가

- Rust 워크스페이스(`n2md-core`, `n2md-gui`, `n2md-cli`)와 Slint GUI: 단일 파일·폴더 일괄·정보 페이지, 진행 로그, 상태바, 다크·라이트 테마, 파일 끌어 놓기(X11·Windows, Wayland 세션은 Xwayland 로 시작)
- Python 없이 전 형식 변환: HWP·HWPX(rhwp), DOCX·PPTX·XLSX·XLS·CSV·EPUB·HTML·TXT·URL(markitdown-core), ODT·RTF(자체 파서), PDF(unpdf, 글자 적은 쪽 OCR, 그림 내보내기), 이미지 OCR(tesseract 실행 파일)
- OCR 언어 기본값 `kor+eng`(한국어를 앞에 두어 한글 띄어쓰기 유지), `N2MD_OCR_LANG` 으로 언어 지정. 한국어 언어팩이 없으면 GUI 기록과 변환 결과에 경고, tesseract 설치 안내 한국어화
- LLM 다듬기 백엔드 세 가지: 로컬 OpenAI 호환 서버, Gemini, 내장 llama.cpp 엔진. 조각 나누기, 표·그림 제외, 낱말·링크 검사로 원문 보존
- GUI "LLM 으로 다듬기" 카드와 설정 파일(API 키는 저장하지 않음)
- 내장 엔진 모델 받기: GUI 단추, `n2md model-download`. 받기 전 크기·약관 확인, 이어받기, sha256 검증, 디스크 여유 확인, 취소
- GUI 디자인 토큰을 UNIM(`docs/branding/design-tokens.md`)과 통일: 색·선·글자·강조·상태색, 모서리, 글꼴 이름을 UNIM `Theme` 과 같은 이름·값으로 정리
- 앱 아이콘 교체: 어두운 타일에 제목 기호 # 와 정리된 글줄(`packaging/n2md.svg` 원본, PNG·ICO 는 여기서 만든다). AppImage·Flatpak 에 scalable SVG 아이콘 설치
- GUI 화면 정돈: 사이드바 대신 머리줄 세그먼트(단일 파일·폴더 일괄), 파일 목록과 옵션 카드 하나(저장 위치·LLM 다듬기·확장자·하위 폴더를 설정 행으로), 아래 동작줄(진행 요약·막대·변환 단추), 접는 로그 서랍, 확장자 고르기 팝업. 빈 목록은 끌어 놓기 영역으로 보인다. 기본 창 800 × 680
- Vulkan GPU 가속. Vulkan 장치가 없으면 CPU 로 동작
- 패키징: AppImage 스크립트(Vulkan 로더 예비본 포함), Flatpak 매니페스트, 릴리스 CI(Linux AppImage, Windows MSI. MSI 는 러너에서 설치·제거까지 시험)
- AppImage 설치 스크립트 `install-appimage.sh`: 사용자 계정에 앱 메뉴 항목·아이콘·`n2md` 명령(`~/.local/bin`)을 등록하고 `--uninstall` 로 지운다. FUSE 가 없으면 풀어서 실행하는 방식으로 잇는다
- AppImage 에 X11 보조 라이브러리(libxkbcommon, libxkbcommon-x11, libxcb-xkb, libXcursor, libXfixes) 예비본. 창 관리자만 깐 시스템이나 컨테이너처럼 이것들이 없으면 GUI 가 시작하지 못한다. AppRun 이 시스템에 없는 것만 잇는다
- HWP·HWPX 문단 사이에 빈 줄을 넣어 Markdown 문단으로 낸다(rhwp 는 줄바꿈 하나로 이어 한 문단으로 보였다). 이것으로 다듬기 결과가 GPU·CPU·Windows 에서 같아졌다
- CLI `--output` 의 폴더가 없으면 만든다
- Windows 실행 파일(`n2md-gui.exe`)에 앱 아이콘과 제품 정보 리소스
- 릴리스 CI: 태그 `v*` 로 실행, 두 배포 파일과 설치 스크립트, `SHA256SUMS` 를 초안 릴리스 하나에 모아 붙이고 본문은 이 파일의 해당 버전 절로 채운다. 태그와 `rust/Cargo.toml` 버전이 다르면 멈춘다
- 라이선스 표기: `THIRD_PARTY_LICENSES.html`, Slint 원문, 정보 화면의 AboutSlint·llama.cpp·Gemma 고지
- 문서: 최상위 README 를 Rust 판 중심으로 재작성, `docs/architecture.md`·`building.md`·`testing.md`, 실측 비교 `rust/COMPARE.md`

### 변경

- 배포판을 GPU(Vulkan) 내장 엔진판 하나로 통일
- 조사 문서 `SLINT_PROTOTYPE.md`·`GUI_FRAMEWORK_RESEARCH.md` 를 `docs/history/` 로 이동

## [0.1.0] 2026-04-05 (Python 판)

### 추가

- **HWP/HWPX 순수 파이썬 파싱**: `olefile` + `zlib`로 HWP 5.0+ 바이너리를 직접 디코딩. 한컴오피스 설치 불필요.
- **PDF 변환 + OCR 자동 fallback**: `PyMuPDF4LLM` 기반 텍스트 추출. 스캔 PDF는 Tesseract OCR로 자동 전환.
- **CJK 언어 자동 감지**: 설치된 Tesseract 언어팩을 자동 탐지하여 한국어/중국어/일본어 OCR 지원.
- **Office 문서 변환**: DOCX (Mammoth), PPTX (python-pptx), XLSX/XLS/CSV (Pandas + tabulate) 지원.
- **Ebook/Web/기타 변환**: EPUB (EbookLib), HTML/URL (BeautifulSoup4 + markdownify), ODT (odfpy), RTF (striprtf) 지원.
- **이미지 OCR**: PNG, JPG, JPEG, BMP, TIFF 이미지에서 Tesseract OCR로 텍스트 추출.
- **GUI (customtkinter)**: 드래그 앤 드롭 지원, 단일 파일/폴더 일괄 변환 2탭 구성, 시스템 테마 자동 감지.
- **CLI (Typer + Rich)**: `python main.py convert <파일>` 명령으로 변환, 출력 경로 및 LLM 모델 옵션 지원.
- **LLM 폴리싱**: Gemini API를 통한 변환 결과 후처리 (`--model` 옵션).
- **크로스플랫폼 런처**: `run.py`로 venv 자동 생성, GUI/CLI/테스트 통합 실행.
- **PyInstaller 빌드**: `build.py`로 Windows 단일 exe 생성.
- **테스트 스위트**: pytest 기반 CLI/컨버터/통합 테스트 및 샘플 파일 생성기.

### 변경

### 수정
