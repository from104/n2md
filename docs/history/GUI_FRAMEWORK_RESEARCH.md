# n2md GUI 프레임워크 리서치 결과

> 작성일: 2026-04-05
> 목적: customtkinter에서 더 나은 GUI 프레임워크로 전환 검토
> 현재 상태: customtkinter + tkinterdnd2, ~370줄 GUI, 2탭 구조 (단일파일/배치)

---

## 현재 프로젝트 특성

- **비즈니스 로직**: `converters/` 모듈 (완전 분리됨, GUI 독립적)
- **GUI 기능**: 파일 드래그앤드롭, 2탭 UI, 진행바, 결과 표시
- **패키징**: PyInstaller (n2md.spec 존재)
- **의존성**: tkinterdnd2, customtkinter
- **규모**: 소형 앱 (GUI ~370줄)

---

## Approach A: GTK4 + libadwaita (Linux) + customtkinter 유지 (Windows)

### 구조
- Linux: PyGObject + GTK4 + libadwaita → 완벽한 GNOME 네이티브
- Windows: 기존 customtkinter 유지

### 장점
- Linux에서 **최고의 네이티브 룩** (libadwaita = GNOME 공식 디자인 시스템)
- Flatpak 패키징이 **가장 자연스러움** (GNOME 앱 표준 경로)
- 드래그앤드롭: GTK4 `Gtk.DropTarget` 네이티브 지원
- Windows는 현재 코드 그대로 유지 → 즉시 적용 가능

### 단점
- **두 벌의 GUI 코드 유지** (핵심 문제)
- GTK4 Python 문서가 부족함 (C 문서 위주)
- GUI 변경할 때마다 양쪽 다 수정해야 함

### 개발 노력
- Linux GUI 재작성: **중간** (~2-3일)
- 유지보수: **높음** (이중 코드베이스)

### 패키징
- Linux Flatpak: **쉬움** (org.gnome 런타임 활용)
- Linux AppImage: 가능하나 GTK4 번들링 복잡
- Windows exe: 기존 PyInstaller 그대로

### 평가: ★★★☆☆
> 네이티브 품질은 최고지만, 이중 코드베이스 유지가 1인 개발자에게 과부하.

---

## Approach B: PySide6/Qt6 단일 크로스플랫폼

### 구조
- 단일 코드베이스로 Linux + Windows 모두 지원
- `QStyle` 시스템으로 플랫폼별 네이티브 스타일 자동 적용

### 장점
- **단일 코드베이스** → 유지보수 최소
- Qt6는 가장 성숙한 크로스플랫폼 GUI 프레임워크
- 드래그앤드롭: `QDragEnterEvent`, `QDropEvent` 완벽 지원
- 풍부한 위젯 세트 (탭, 프로그레스바, 파일 다이얼로그 등)
- **거대한 커뮤니티 + 문서** → AI 바이브코딩에 최적
- Qt Designer로 UI 시각적 편집 가능

### 단점
- GNOME에서 **"거의 네이티브"** 수준 (완벽하진 않음)
  - Qt6 + `QGnomeTheme`이 GTK 테마를 읽지만, libadwaita 앱과 미묘한 차이
  - 둥근 모서리, 헤더바 스타일 등에서 차이 발생
  - `kvantum` 테마 엔진으로 개선 가능하나 사용자 설정 필요
- 패키지 크기가 큼 (~80-150MB)
- LGPL 라이선스 (상업적 사용시 주의, 오픈소스면 무관)

### 개발 노력
- GUI 재작성: **중간** (~2-3일, customtkinter와 개념이 유사)
- 유지보수: **낮음** (단일 코드)

### 패키징
- Linux Flatpak: **가능** (kde 런타임 사용, 약간 이질적)
- Linux AppImage: **쉬움** (Qt 앱 AppImage 지원 우수)
- Linux Snap: **쉬움**
- Windows exe: **쉬움** (PyInstaller + PySide6 잘 작동)
- `Nuitka`와 궁합 좋음 → 더 작은 바이너리

### 평가: ★★★★☆
> 실용적 최적해. 네이티브 느낌이 95% 수준이지만 단일 코드베이스의 가치가 큼.

---

## Approach C: Tauri + Python 백엔드

### 구조
- Rust 기반 Tauri가 웹뷰(WebKitGTK/WebView2) 제공
- Python 백엔드를 sidecar로 실행
- 프론트엔드: HTML/CSS/JS (React, Svelte 등)

### 장점
- **가장 예쁜 UI** 가능 (웹 기술의 자유도)
- 매우 작은 바이너리 (Electron 대비 1/10)
- Linux에서 WebKitGTK 사용 → GNOME 통합 양호

### 단점
- **아키텍처 복잡도 극대화**: Rust + Python + JavaScript 3개 언어
- Python sidecar 통신: IPC 브릿지 직접 구현 필요 (stdin/stdout 또는 HTTP)
- 디버깅 난이도 급상승
- Python 바이너리를 별도로 패키징해서 Tauri에 번들해야 함
- 드래그앤드롭: 웹뷰 레벨에서 구현 (가능하나 네이티브 파일 경로 획득이 까다로움)
- 바이브코딩으로 관리하기엔 **너무 많은 움직이는 부품**

### 개발 노력
- **높음** (~1-2주): Tauri 설정 + IPC 브릿지 + 프론트엔드 + 패키징
- 유지보수: **높음** (3개 언어 스택)

### 패키징
- Linux: Tauri가 .deb/.AppImage 자동 생성 (하지만 Python sidecar 번들링 수동)
- Windows: .msi/.exe 생성 가능 (Python 번들링 필요)
- Flatpak: 공식 미지원, 수동 구성 복잡

### 평가: ★★☆☆☆
> 과도한 복잡성. 소형 유틸리티 앱에 이 구조는 오버엔지니어링.

---

## Approach D: GTK4 everywhere (Windows 포함)

### 구조
- PyGObject + GTK4로 단일 코드베이스
- Windows에서도 GTK4 실행

### 장점
- Linux GNOME에서 **완벽한 네이티브**
- 단일 코드베이스

### 단점
- **Windows에서 GTK4가 매우 불안정**
  - MSYS2를 통한 설치 필요 (일반 사용자에게 불가능)
  - 한글 입력(IME) 문제 빈번
  - 렌더링 아티팩트, 테마 깨짐
  - Windows에서 "외국 앱" 느낌 강함
- PyInstaller로 GTK4 Windows 패키징: **매우 어려움**
  - GLib, GObject, Pango, Cairo 등 네이티브 라이브러리 전부 번들 필요
  - DLL 의존성 지옥
- 커뮤니티 지원 부족 (Windows + PyGObject 조합)

### 개발 노력
- GUI 작성: **중간** (~2-3일)
- 유지보수: 낮음 (단일 코드)
- **하지만** Windows 패키징에서 시간 폭발

### 패키징
- Linux Flatpak: **최고** (네이티브 경로)
- Windows exe: **극히 어려움** → 사실상 현실적이지 않음

### 평가: ★★☆☆☆
> Linux 전용이라면 최고. Windows 지원이 필요하면 탈락.

---

## Approach E: Electron

### 구조
- Node.js + Chromium 번들
- Python은 child_process 또는 HTTP 서버로 연결

### 장점
- 웹 기술로 자유로운 UI
- 거대한 생태계

### 단점
- **앱 크기 200MB+** (Chromium 통째로 번들)
- 메모리 사용량 과다 (RAM 300MB+)
- 소형 유틸리티에 부적절
- Python 브릿지 필요 (Tauri와 동일 문제)

### 평가: ★☆☆☆☆
> 문서 변환 유틸리티에 Electron은 대포로 모기 잡기.

---

## 추가 옵션 검토

### BeeWare / Toga
- 각 플랫폼 네이티브 위젯 사용 (Linux=GTK, Windows=WinForms)
- **문제**: 아직 미성숙. 위젯 세트 제한적 (탭 뷰, 복잡한 레이아웃 부족)
- 드래그앤드롭: 미지원 또는 실험적
- Briefcase로 패키징 가능하나 불안정
- **평가: ★★☆☆☆** — 미래가 밝지만 아직 프로덕션에 쓰기엔 이름

### Flet (Flutter for Python)
- Flutter 엔진으로 렌더링 → 모든 플랫폼 동일한 UI
- Material Design 3 기본
- **장점**: 매우 적은 코드로 예쁜 UI, 핫 리로드, Python만으로 개발
- **단점**:
  - "네이티브" 룩이 아님 (Material Design = Google 스타일)
  - GNOME 사용자에게 이질감
  - 드래그앤드롭: `ft.Draggable`/`ft.DragTarget` 지원 (앱 내부), 파일 시스템 드래그앤드롭은 제한적
  - 패키징: `flet build` 명령으로 가능하나 아직 성숙하지 않음
  - Flutter 엔진 번들 → 크기 ~50-80MB
- **평가: ★★★☆☆** — 빠른 개발에는 좋으나 네이티브 룩 요구사항과 충돌

---

## 패키징 도구 비교

| 도구 | 용도 | PySide6 호환 | GTK4 호환 | 비고 |
|------|------|:---:|:---:|------|
| **PyInstaller** | exe/단일바이너리 | ✅ 우수 | ⚠️ 어려움 | 가장 널리 쓰임, 검증됨 |
| **Nuitka** | 네이티브 컴파일 | ✅ 우수 | ⚠️ 가능 | 더 작은 바이너리, 더 빠른 실행 |
| **cx_Freeze** | exe | ✅ 가능 | ⚠️ 가능 | PyInstaller 대안 |
| **Briefcase** | 크로스플랫폼 | ✅ 가능 | ⚠️ 실험적 | BeeWare 생태계 |
| **flatpak-builder** | Flatpak | ✅ 가능 | ✅ 최적 | GNOME 앱 표준 |
| **snapcraft** | Snap | ✅ 가능 | ✅ 가능 | Ubuntu 생태계 |
| **appimage-builder** | AppImage | ✅ 가능 | ⚠️ 복잡 | 범용 Linux |

---

## 최종 추천

### 1순위: PySide6 (Approach B) ⭐

**이유:**
1. **단일 코드베이스** → 젓가락 타이핑의 효율 극대화
2. **성숙한 생태계** → 문제 발생시 해결책 풍부, AI 코딩 지원 최고
3. **드래그앤드롭 완벽 지원**
4. **패키징 검증됨** → PyInstaller/Nuitka 모두 잘 작동
5. GNOME에서 95% 네이티브 (완벽하진 않지만 실용적으로 충분)
6. 현재 customtkinter GUI (~370줄)를 PySide6로 포팅하면 비슷한 코드량

**구체적 전환 계획:**
```
1. gui_qt.py 생성 (PySide6 기반)
2. QTabWidget으로 2탭 구성
3. QDragEnterEvent/QDropEvent로 드래그앤드롭
4. converters/ 모듈 그대로 사용
5. PyInstaller로 Windows exe / Nuitka 대안
6. Flatpak manifest 작성 (kde runtime 기반)
7. AppImage도 가능
```

**예상 소요: 2-3일**

### 2순위: GTK4 + libadwaita Linux 전용 (Approach A 변형)

**Windows 지원을 포기할 수 있다면:**
- Flatpak 배포 → GNOME 사용자에게 완벽한 경험
- 코드량도 PySide6와 비슷
- 하지만 Windows 지원 포기는 큰 결정

### 비추천
- **Tauri/Electron**: 소형 앱에 과도한 복잡성
- **GTK4 Windows**: Windows 지원 품질 미달
- **BeeWare/Toga**: 아직 미성숙
- **Flet**: 네이티브 룩 요구사항과 불일치

---

## 한줄 결론

> **PySide6로 가라.** 단일 코드베이스, 검증된 패키징, 충분한 네이티브 룩.
> 젓가락으로 코딩하는 개발자에게 "유지보수할 코드가 하나"라는 것이 최고의 가치다.
