# Rust 변환기와 Python 판 비교 (2단계)

`examples/compare.rs` 로 측정했다. Rust 쪽은 대체 경로(`N2MD_NO_FALLBACK=1`) 없이 돌렸다. 단어 일치는 기호를 뺀 단어 묶음의 Dice 계수다. R/P 는 Rust/Python 이다. 한글 샘플(보고서·발표 등)은 `.venv` 의 python-docx·python-pptx·openpyxl·odfpy·ebooklib 으로 만든 시험용 파일이다.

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
| PPTX | 슬라이드 구분이 `<!-- Slide number: N -->` + `#` 제목 (Python 은 `## Slide N` / `### 제목` / `---`). 표·그림을 Rust 만 냄 | Rust 나음, 구분 형식 다름 |
| XLSX | 열 정렬 없는 표, 시트 제목 `## 이름` (Python 은 `## Sheet: 이름`). 수식 칸은 캐시 값이 있으면 값(Python 은 nan) | 같음 |
| XLS | Python 판은 `xlrd` 가 requirements 에 없어 실패 | Rust 나음 |
| CSV | 같은 내용, 열 정렬만 다름 | 같음 |
| HTML | 그림을 `![alt](src)` 로 냄 (Python 은 뺌) | 같음 |
| EPUB | 앞에 제목·언어·식별자 메타 줄. Python 은 장마다 `xml version=...` 찌꺼기가 섞임 | Rust 나음 |
| ODT | 표·목록을 냄 (Python 은 문단 글자만) | Rust 나음 |
| RTF | 같음 | 같음 |
| TXT | Python 판 미지원 | Rust 만 |

Rust 출력이 더 나쁜 경우: 확인된 것은 합성 HWPX 한 건이며 브리지 대체로 처리된다. PPTX 슬라이드 구분 형식은 Python 판과 다르다(주석 줄).
