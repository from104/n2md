# n2md

HWP·PDF·Office 문서를 Markdown 으로 바꾸는 n2md(Rust+Slint 판)의 디자인 시스템이다. 색·글자·간격·모서리는 UNIM 디자인 토큰(`unim/docs/branding/design-tokens.md`)의 기준값을 그대로 쓰고, UNIM 에 없는 값만 "n2md 확장"으로 더한다. 기본 테마는 다크, 라이트가 짝이다.

## 원칙

- **한 화면에 한 가지 일.** 처음 화면에서 눈에 들어오는 것은 끌어 놓기 영역과 "파일 추가" 하나다. 옵션은 그 아래 카드 하나에 설정 행으로 묶는다.
- **테두리는 적게.** 한 줄짜리 옵션마다 카드를 만들지 않는다. 카드 안 행은 `line` 구분선으로 나눈다.
- **상태는 글자 색으로.** 완료 `ok`, 변환 중 `accent`, 실패 `error`, 대기 `text-faint`. 행 전체를 칠하지 않는다.
- **강조는 둘로 나눈다.** 글자·테두리·링크는 `accent`, 흰 글자를 얹는 바탕은 `accent-bg`. 다크에서 두 값이 다르다.
- **로그는 접어 둔다.** 진행은 아래 동작줄의 얇은 막대와 한 줄 요약으로 보이고, 로그는 서랍으로 연다.

## 화면 골격 (기본 창 800 × 680)

| 영역 | 높이 | 내용 |
|---|---|---|
| 머리줄 | `size-header` 56 | 왼쪽 앱 아이콘 + n2md, 가운데 [단일 파일 \| 폴더 일괄] 세그먼트, 오른쪽 테마·정보 아이콘. 아래 `line` 1px |
| 본문 | 나머지 | 안쪽 여백 `space-4`. 파일 목록 카드(또는 빈 상태의 끌어 놓기 영역) + 옵션 카드, 사이 `space-3` |
| 아래 동작줄 | `size-footer` 64 | `surface` 바탕. 왼쪽 진행 요약·막대, 오른쪽 주 버튼(`size-button` 40) |
| 로그 서랍 | 150 | `field` 바탕, mono `log` 글자. 평소 닫힘 |

## 컴포넌트 규칙

- **세그먼트**: 바탕 `raised`, 안쪽 3px. 선택된 칸은 `surface` + `shadow-raised`, 칸 높이 `size-seg-item`, 모서리 `radius-sm`.
- **파일 목록**: 머리 44px(제목 `section` + 개수 `caption`, 오른쪽 "＋ 추가"·"비우기" 보조 버튼). 줄 `size-table-row` 40, 파일 이름 뒤에 경로를 `text-faint` 로. 오른쪽 끝에 상태 글자와 삭제 ✕(hover 시 `error-soft` 바탕, `error` 글자).
- **옵션 행**: 높이 `size-row` 48. 왼쪽 88px 이름(`text-dim`, 12px), 가운데 값, 오른쪽 끝에 스위치나 "변경" 링크(`accent`).
- **스위치**: 44 × 26, 손잡이 20 흰색. 켜짐 `accent-bg`, 꺼짐 `off`.
- **확장자**: 옵션 행 안에 `accent-soft` 바탕 칩 8개까지, 나머지는 `+N` 칩(`raised`). "변경"으로 팝업에서 고른다.
- **주 버튼**: `accent-bg`, hover `accent-bg-hover`, 글자 `on-accent`, 모서리 `radius-md`. 화면 폭을 다 쓰지 않는다.
- **끌어 놓기 영역**: `line-strong` 1.5px 점선, 모서리 `radius-card`. 가운데 48px `accent-soft` 아이콘 + 안내 + "파일 추가".

## 앱 아이콘

어두운 타일에 제목 기호 # 와 정리된 글줄. 원본은 n2md 저장소 `rust/packaging/n2md.svg`, PNG·ICO 는 여기서 만든다. 16px 에서도 # 가 남는다.
