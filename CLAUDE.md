# CLAUDE.md — n2md

## 프로젝트 개요

**n2md (Nothing to Markdown)** — 다양한 문서 포맷을 Markdown으로 변환하는 도구.
HWP, PDF, DOCX, PPTX, XLSX, EPUB, HTML, ODT, RTF, 이미지 등을 지원한다.
GUI(customtkinter)와 CLI(Typer) 두 가지 인터페이스를 제공한다.

## 아키텍처

```
main.py              # CLI 진입점 (Typer). get_converter(), llm_polish()
gui.py               # GUI 진입점 (customtkinter + tkinterdnd2 드래그앤드롭)
run.py               # 크로스플랫폼 런처 (venv 자동 생성, gui/convert/test 명령)
build.py             # PyInstaller 빌드 스크립트 (Windows 단일 exe)
converters/          # 변환 엔진 모듈
  base.py            # BaseConverter ABC — convert(file_path) -> str
  hwp.py             # HWP 5.0+ 순수 파이썬 파싱 (olefile + zlib)
  hwpx.py            # HWPX 파싱
  pdf.py             # PyMuPDF4LLM + Tesseract OCR fallback
  docx.py            # Mammoth + markdownify
  pptx.py            # python-pptx
  excel.py           # Pandas + tabulate
  ebook.py           # EbookLib
  web.py             # BeautifulSoup4 + markdownify
  odf.py             # odfpy
  rtf.py             # striprtf
  image.py           # Tesseract OCR (CJK 자동 감지)
tests/               # pytest 테스트
  conftest.py        # 공통 fixtures
  test_cli.py        # CLI 명령어 테스트
  test_converters.py # 컨버터 단위 테스트
  test_runner.py     # 통합 테스트
  generate_samples.py # 테스트 샘플 생성
sample_files/        # 테스트용 샘플 파일들
```

## 개발 환경

- **Python 3.x** + venv (`venv/` 디렉토리)
- 의존성: `pip install -r requirements.txt`
- OCR 사용 시: Tesseract 설치 필요 (`tesseract-ocr`, `tesseract-ocr-kor`)
- LLM 폴리싱: `GEMINI_API_KEY` 환경변수 설정

## 주요 명령어

```bash
# GUI 실행
python gui.py

# CLI 변환
python main.py convert <파일경로> [--output <출력경로>] [--model <모델명>]

# 런처 사용
python run.py gui          # GUI
python run.py convert ...  # CLI
python run.py test         # 테스트

# 테스트
python -m pytest tests/ -v
python -m pytest tests/ --cov=. --cov-report=html

# 빌드 (Windows exe)
python build.py
```

## 코딩 컨벤션

- 새 포맷 추가 시: `BaseConverter`를 상속하고 `convert(file_path) -> str` 구현
- 새 컨버터는 `converters/__init__.py`의 `__all__`에 등록
- `main.py`의 `get_converter()` 함수에 확장자 매핑 추가
- 한국어 주석/메시지 사용
- 라이선스: MIT (AGPL 의존성 주의: pyhwp, pymupdf, ebooklib)

## 주의사항

- HWP 파서는 외부 의존성 없이 바이너리를 직접 파싱한다 — 한컴오피스 불필요
- PDF 변환 시 텍스트가 적으면 자동으로 OCR fallback 수행
- GUI는 Windows/Linux 다크/라이트 테마 자동 감지
- `gui.py`에서 `main.py`의 `get_converter`를 import하여 사용
