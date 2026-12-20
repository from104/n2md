# Rust 변환기와 Python 판 비교 (2단계)

`examples/compare.rs` 로 측정했다. Rust 쪽은 Python 대체 경로 없이 돌렸다. 단어 일치는 기호를 뺀 단어 묶음의 Dice 계수다. R/P 는 Rust/Python 이다. 한글 샘플(보고서·발표 등)은 `.venv` 의 python-docx·python-pptx·openpyxl·odfpy·ebooklib 으로 만든 시험용 파일이다.

| 파일 | 변환기 | Rust | Python | 단어 일치 | 표 줄 R/P | 제목 R/P | 목록 R/P | 그림 R/P |
|---|---|---|---|---|---|---|---|---|
| hwp 예제.hwp | rhwp | 402ms | 5613ms | 1.00 | 391/391 | 0/0 | 9/9 | 0/0 |
| hwpx 예제.hwpx | rhwp | 375ms | 2838ms | 1.00 | 391/391 | 0/0 | 9/9 | 0/0 |
| sample_files/test.hwpx | rhwp | 실패 → 브리지 | 성공 | | | | | |
| 보고서.docx | markitdown | 10ms | 2950ms | 1.00 | 4/4 | 2/0 | 5/6 | 1/1 |
| 발표.pptx | markitdown | 1ms | 2829ms | 0.70 | 3/0 | 3/6 | 0/0 | 1/0 |
| 실적.xlsx | markitdown | 1ms | 2947ms | 0.88 | 7/7 | 2/2 | 0/0 | 0/0 |
| 실적.xls | markitdown | 0ms | 실패 (xlrd 없음) | | 7/0 | 2/0 | | |
| 명단.csv | markitdown | 0ms | 2816ms | 1.00 | 3/3 | 0/0 | 0/0 | 0/0 |
| 안내.html | markitdown | 0ms | 2768ms | 0.93 | 2/2 | 2/2 | 6/6 | 1/0 |
| 이야기.epub | markitdown | 0ms | 2852ms | 0.60 | 0/0 | 3/3 | 4/4 | 0/0 |
| 회의록.odt | odt | 0ms | 2770ms | 1.00 | 2/0 | 2/2 | 2/0 | 0/0 |
| 공문.rtf | rtf | 0ms | 2757ms | 1.00 | 0/0 | 0/0 | 1/1 | 0/0 |
| 메모_cp949.txt | markitdown | 0ms | 미지원 | | | | | |
| sample_files 의 docx·html·odt·rtf·csv | | | | 1.00 | 같음 | 같음 | | |

Python 시간의 대부분(약 2.7초)은 인터프리터와 라이브러리 기동이다.

## 형식별 차이

| 형식 | 차이 | 판정 |
|---|---|---|
| HWP·HWPX | 본문·표 같음. Python 판은 목차 등에 깨진 글자("斺ȃ")가 섞이고 rhwp 는 없음. 합성 최소 HWPX(`sample_files/test.hwpx`)는 rhwp 가 읽지 못해 브리지로 넘김 | Rust 나음 |
| DOCX | 제목이 `#` ATX 형식 (Python 은 `===`/`---` 밑줄 형식). 그림 data URI 유지 | 같음 |
| PPTX | 슬라이드 구분을 Python 판 형식(`## Slide N` / `### 제목` / `---`)으로 맞춤(3단계). 표·그림을 Rust 만 냄 | Rust 나음 |
| XLSX | 열 정렬 없는 표, 시트 제목 `## 이름` (Python 은 `## Sheet: 이름`). 수식 칸은 캐시 값이 있으면 값(Python 은 nan) | 같음 |
| XLS | Python 판은 `xlrd` 가 requirements 에 없어 실패 | Rust 나음 |
| CSV | 같은 내용, 열 정렬만 다름 | 같음 |
| HTML | 그림을 `![alt](src)` 로 냄 (Python 은 뺌) | 같음 |
| EPUB | 앞에 제목·언어·식별자 메타 줄. Python 은 장마다 `xml version=...` 찌꺼기가 섞임 | Rust 나음 |
| ODT | 표·목록을 냄 (Python 은 문단 글자만) | Rust 나음 |
| RTF | 같음 | 같음 |
| TXT | Python 판 미지원 | Rust 만 |

Rust 출력이 더 나쁜 경우: 합성 HWPX 한 건. 3단계에서 단순 HWPX 글자 추출을 넣어 Python 없이 변환된다.

## PDF 후보 비교 (3단계)

시험 파일: `sample_files/test.pdf`, LibreOffice 로 만든 한글 PDF(보고서·실적·회의록), HWP 예제의 Python 출력을 DOCX 로 다시 만들어 PDF 로 바꾼 116쪽 표 문서(운영보고서), 보고서 1쪽을 그림으로만 담은 스캔 PDF. 표 행 일치는 운영보고서의 원본 표 행 385개 중 칸 내용이 그대로 나온 행의 비율이다.

| 후보 (라이선스) | 운영보고서 표 행 | 운영보고서 시간 | 보고서 (목록·표) | 회의록 (목록·표) | 실적 (선 없는 표) | 문제 |
|---|---|---|---|---|---|---|
| Python pymupdf4llm (AGPL, 기준) | 320/385 (83%) | 9459ms | 목록 유지, 표 앞에 목록 한 줄이 섞임 | 목록·표를 글자로 냄 | 표 없음 | |
| **unpdf 0.57.1 (MIT)** | 317/385 (82%) | **69ms** | 표 유지, 글머리표 목록을 2열 표로 냄(후처리로 복원) | 표 유지, 목록은 한 줄 | 표 없음 | 마지막 문단 위치가 표 앞으로 감 |
| edgeparse-core 0.3.2 (Apache-2.0) | 319/385 (83%) | 959ms | 목록이 두 칸으로 겹침 | 글자 순서 뒤섞임 | 글자 순서 뒤섞임 | 스캔 PDF 1.6초 |
| pdf_oxide 0.3.78 (MIT/Apache-2.0) | 240/385 (62%) | 470ms | 기울임 글꼴 부분이 문서 끝으로 밀림(읽기 순서 바꾸면 해결) | 가장 좋음 | 표 2개 모두 정확 | 문장 끝 마침표를 지움(운영보고서 904개 중 16개) |
| pdf-extract 0.12.1 (MIT) | 0 (표 없음) | 995ms | 글자만 | 글자만 | 글자만 | 구조 없음 |

pdfium-render(MIT/Apache-2.0)는 PDFium 동적 라이브러리를 따로 배포해야 해서 빼고, lopdf 계열은 pdf-extract 로 대신 보았다.

unpdf 를 골랐다. 큰 표 문서의 정확도가 Python 판과 같고(82% / 83%), 가장 빠르고, 글자를 잃지 않으며(마침표 904/904), `raster` 기능으로 스캔 쪽을 그림으로 그려 OCR 에 넘길 수 있다. pdf_oxide 는 작은 문서 품질이 가장 좋지만 글자를 잃어 제외했다.

### PDF 결과 (CLI, Python 없는 환경)

| 파일 | Rust | Python | 비고 |
|---|---|---|---|
| test.pdf | 같은 글자 | | |
| 보고서.pdf | 제목·굵게·목록·표 유지 | 목록 유지, 표 첫 행에 목록 줄이 섞임 | Rust 는 마지막 문단이 표 앞으로 감 |
| 운영보고서.pdf (116쪽) | 표 행 82%, 약 0.1초 | 표 행 83%, 9.5초 | 비슷함 |
| 스캔.pdf | 300dpi 로 그려 tesseract 호출 | 같은 방식 | gofu 에 tesseract 가 없어 글자 인식은 미검증. 그린 쪽 그림과 호출 인자(`stdout -l eng+kor`)는 가짜 tesseract 로 확인 |

Python 판은 그림을 `<이름>_images/` 폴더에 PNG 로 저장하고 참조한다. Rust 판은 PDF 안 그림을 내보내지 않는다.

## OCR (4단계, tesseract 5.5.0 + kor·eng)

| 파일 | Rust | Python | 결과 |
|---|---|---|---|
| sample_files/test.png (영문) | 0.18초 | 3.1초 | 같은 글자 (`Thisisa testimage text`) |
| 스캔.png (한글 1쪽, 150dpi) | 0.40초 | 3.5초 | 비슷함. 둘 다 굵게·기울임 글자를 잘못 읽음 |
| 스캔.pdf (한글 1쪽) | 0.98초 | 4.3초 | 비슷함. Rust 는 "첫째 단계"를 맞게 읽고 Python 은 "Ala 단계" |
| 스캔2쪽.pdf (표 문서 2쪽) | 3.2초 | 7.3초 | 2275B / 2194B, 숫자·기호 몇 군데만 다름 |

두 판 모두 쪽을 300dpi 로 그려 같은 tesseract 를 부르므로 품질은 사실상 같다. 차이는 그리는 엔진(unpdf raster / PyMuPDF)의 글꼴 표현에서 온다.

## PDF 그림 내보내기 (4단계)

글자가 있는 PDF(그림.pdf: JPEG 1장, PNG 1장)에서 Rust·Python 모두 `그림_images/그림.pdf-0-0.png`, `그림.pdf-0-1.png` 두 파일을 만들고 문서 끝에 링크한다. 링크 경로는 둘 다 입력 경로 기준이다. 다른 점: Python 판은 그림이 없어도 빈 `_images` 폴더를 만들고, Rust 판은 만들지 않는다.
