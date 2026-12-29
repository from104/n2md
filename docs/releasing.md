# 릴리스

배포 형식은 Windows MSI, Linux AppImage 와 `install-appimage.sh` 다. 둘 다 GPU(Vulkan) 내장 엔진판이다. `.github/workflows/rust-release.yml` 이 만든다.

## CI 가 하는 일

| 실행 조건 | 결과 |
|---|---|
| `rust/` 나 워크플로를 바꾼 PR, 수동 실행 | Actions 산출물 `n2md-linux-x86_64`, `n2md-windows-x86_64` |
| 태그 `v*` (옛 이름 `rust-v*` 도) | 위 산출물과 `SHA256SUMS` 를 붙인 초안 릴리스 |

- Linux (ubuntu-22.04): 시스템 의존성 → Vulkan SDK 1.4.335.0 → SPIRV-Headers(`vulkan-sdk-1.4.335.0` 태그) → AppImage 런타임 → `packaging/build_appimage.sh`.
- Windows (windows-latest): Vulkan SDK 와 VulkanRT → SPIRV-Headers → MSVC 환경·Ninja → `cargo build --profile dist` → 실행 파일의 VC++ 런타임 의존 검사 → WiX 3 로 MSI → 러너에서 무인 설치, `n2md --version`, 제거.
- release (태그일 때만): 태그와 `rust/Cargo.toml` 의 버전이 다르거나 `CHANGELOG.md` 에 그 버전 절이 없으면 실패한다.

릴리스 본문은 `CHANGELOG.md` 의 `## [<버전>]` 절을 그대로 쓴다. 릴리스 노트를 따로 쓰지 않는다. 본문에서는 상대 링크가 동작하지 않으므로 그 절의 링크는 전체 주소로 적는다.

CI 는 GUI 를 띄우지 않고 AppImage 를 실행하지도 않는다. 아래 확인 목록은 사람이 본다.

## 절차

1. 다음 판에 들어갈 PR 을 `main` 에 병합한다.
2. 버전을 올린다. 새 기능이 있으면 가운데 자리, 수정만 있으면 끝자리를 올린다.
   - `rust/Cargo.toml` 의 `[workspace.package] version`
   - `rust/packaging/io.github.from104.n2md.metainfo.xml` 에 `<release>` 추가
   - `rust/` 에서 `cargo update -w` 로 `Cargo.lock` 맞추기
3. `CHANGELOG.md` 의 `## [Unreleased]` 를 `## [<버전>] <날짜>` 로 바꾸고 위에 빈 `## [Unreleased]` 를 둔다. 날짜는 태그를 올리는 날로 metainfo 와 함께 맞춘다.
4. 라이선스 목록을 다시 만든다. n2md 자신의 버전도 들어 있다([building.md](building.md#라이선스-목록)).
5. 정보 화면의 버전이 보이는 `docs/screenshots/rust-about.png` 를 다시 찍는다.
6. [자동 시험](testing.md#단위-테스트와-lint)을 돌린다.
7. PR 이나 수동 실행의 산출물로 아래 "태그 전 확인"을 마친다.
8. 태그를 올린다.

   ```bash
   git tag v<버전>
   ```

   ```bash
   git push origin v<버전>
   ```

9. 초안 릴리스의 파일을 받아 `sha256sum -c SHA256SUMS` 로 확인하고 설치·실행해 본 뒤 게시한다.

태그 실행이 실패하면 고친 커밋을 `main` 에 넣는다. 게시 전이면 태그와 초안을 지우고 같은 버전으로 다시 올릴 수 있다. 게시한 버전은 다시 쓰지 않고 끝자리를 올린다.

## 태그 전 확인

개발 PC 와 CI 러너에는 VC++ 런타임과 한글 글꼴이 있어 없는 환경에서만 나는 결함이 드러나지 않는다. 깨끗한 가상 머신과 컨테이너에서 본다. 방법은 [testing.md](testing.md#실기-시험).

Windows (MSI):

- [ ] Visual C++ 재배포 패키지가 없는 PC 에서 GUI 와 CLI 가 시작한다
- [ ] 이전 판 위에 설치하면 하나만 남고 설정이 유지된다
- [ ] 시작 메뉴, 새 터미널의 `n2md --version`
- [ ] 파일 변환, 폴더 일괄, 끌어 놓기, 열기·폴더, 다시 변환
- [ ] 엔진 목록에 "내장 엔진"이 있고 모델 받기와 다듬기가 된다
- [ ] 제거하면 설치 폴더가 없어지고 설정과 모델은 남는다

Linux (AppImage, `install-appimage.sh`):

- [ ] Ubuntu 와 Fedora 에서 GUI 가 시작하고 한글이 바르게 보인다
- [ ] 설치, 덮어 설치, `--uninstall`
- [ ] 변환, 모델 받기, 내장 엔진 다듬기

공통:

- [ ] OpenRouter 키 저장, 재실행 뒤 유지, 지우기
- [ ] OpenRouter 로 실제 문서 하나를 다듬는다
- [ ] README 의 "알려진 제한"이 이번 판과 맞다

## 0.3.0 에서 아직 확인하지 않은 것

2026-12-30 기준이다. 확인하면 지우고 결과가 다르면 README 와 CHANGELOG 를 고친다.

| 항목 | 지금까지 확인한 것 | 남은 것 |
|---|---|---|
| OpenRouter | 모델 ID 를 `GET /api/v1/models` 와 대조, 모의 서버 시험, 키 저장·지우기 | 실제 키로 호출 |
| 내장 그래픽 PC 의 CPU 자동 선택 | UHD 630 PC 에서 층 수를 직접 바꿔 GPU 약 120초, CPU 약 82초 | 자동으로 CPU 가 골라지는지. `N2MD_LLM_STATS=1` 의 `gpu_layers=0` 으로 본다 |
| 수정판 MSI | VC++ 런타임이 없는 가상 머신에서 새 실행 파일이 시작함. 설치·제거는 이전 MSI 로 확인 | 최종 커밋으로 만든 MSI 의 설치·실행·제거 |
| CI 의 VC++ 런타임 의존 검사 | 단계 추가 | 첫 실행 |
| 모델 이어받기 속도 표시 | Linux 화면 | Windows 화면 |
| 0.2.0 의 VC++ 런타임 문제 | 이후 시험용 MSI 에서 재현, 0.2.0 소스에 처리 없음 | 배포된 0.2.0 파일로는 시험하지 않음 |
