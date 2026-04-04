# 변경 이력

이 프로젝트의 주요 변경 사항을 기록합니다.

형식은 [Keep a Changelog]를 기반으로 하며, [Semantic Versioning]을 따릅니다.

## [0.1.0] 2026-04-05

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
