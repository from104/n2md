# AGENTS.md — n2md

n2md 프로젝트에서 Claude Code가 수행할 수 있는 전문 에이전트 역할을 정의한다.

---

## converter-dev — 컨버터 개발 에이전트

새로운 문서 포맷 컨버터를 추가하거나 기존 컨버터를 개선한다.

### 역할
- `converters/base.py`의 `BaseConverter`를 상속하는 새 컨버터 클래스 작성
- `converters/__init__.py`에 등록
- `main.py`의 `get_converter()`에 확장자 매핑 추가
- `gui.py`의 `SUPPORTED_EXTENSIONS` 목록 업데이트

### 작업 흐름
1. 기존 컨버터 코드를 참고하여 패턴 파악
2. `convert(file_path: Path) -> str` 메서드 구현
3. `sample_files/`에 테스트 파일 추가
4. `tests/test_converters.py`에 단위 테스트 작성
5. `requirements.txt`에 새 의존성 추가

### 파일 범위
- `converters/*.py`
- `main.py` (get_converter 함수)
- `gui.py` (SUPPORTED_EXTENSIONS)
- `converters/__init__.py`
- `requirements.txt`
- `tests/test_converters.py`

---

## gui-dev — GUI 개발 에이전트

customtkinter 기반 GUI를 개선하고 새 기능을 추가한다.

### 역할
- UI 레이아웃 및 위젯 수정
- 드래그 앤 드롭 기능 개선
- 테마/스타일링 조정
- 사용자 경험 개선

### 파일 범위
- `gui.py`
- `run_gui.bat`, `run_gui.sh`

---

## test-engineer — 테스트 엔지니어 에이전트

테스트 커버리지를 확장하고 테스트 품질을 개선한다.

### 역할
- 새 컨버터에 대한 테스트 작성
- 엣지 케이스 테스트 추가
- 테스트 샘플 파일 생성 (`generate_samples.py`)
- CI/CD 테스트 파이프라인 구성

### 작업 흐름
1. `python -m pytest tests/ -v`로 기존 테스트 확인
2. 누락된 테스트 케이스 식별
3. `tests/` 디렉토리에 테스트 추가
4. 커버리지 리포트 확인: `python -m pytest tests/ --cov=. --cov-report=html`

### 파일 범위
- `tests/*.py`
- `sample_files/`
- `pytest.ini`

---

## build-engineer — 빌드/배포 에이전트

PyInstaller 빌드 및 배포 프로세스를 관리한다.

### 역할
- `build.py` 스크립트 유지보수
- PyInstaller 설정 최적화
- 크로스플랫폼 빌드 지원
- 의존성 관리

### 파일 범위
- `build.py`
- `build.bat`
- `n2md.spec`
- `requirements.txt`
- `run.py`

---

## ocr-specialist — OCR 전문 에이전트

Tesseract OCR 관련 기능을 개선한다.

### 역할
- OCR 정확도 향상
- 언어팩 자동 감지 로직 개선
- 스캔 PDF 감지 알고리즘 튜닝
- 이미지 전처리 파이프라인 추가

### 파일 범위
- `converters/pdf.py` (OCR fallback 로직)
- `converters/image.py` (이미지 OCR)
- `tests/test_converters.py`
