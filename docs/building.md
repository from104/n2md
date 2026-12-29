# 빌드·패키징·릴리스

## 준비

- Rust stable (edition 2024). 워크스페이스는 `rust/`.
- Linux GUI 빌드: `libfontconfig1-dev libxkbcommon-dev libwayland-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev` (Debian·Ubuntu 이름).
- 내장 엔진: CMake, C++ 컴파일러 (llama.cpp 를 함께 빌드한다).
- GPU 판: Vulkan 헤더·로더(`libvulkan-dev`), 셰이더 컴파일러 `glslc`, SPIRV-Headers (아래 "Vulkan 빌드").

## 기능 플래그

| 기능 (`n2md-gui`·`n2md-cli` 공통) | 내용 |
|---|---|
| (없음) | 변환과 로컬 서버·Gemini·OpenRouter 다듬기. 개발 기본 |
| `embedded-llm` | llama.cpp 내장 엔진, CPU 만 |
| `embedded-llm-vulkan` | 내장 엔진 + Vulkan GPU 가속. **배포판** |

```bash
cd rust
cargo build --release                       # 개발용, 내장 엔진 없음
cargo build --release --features n2md-gui/embedded-llm,n2md-cli/embedded-llm
cargo build --profile dist -p n2md-gui -p n2md-cli \
  --features n2md-gui/embedded-llm-vulkan,n2md-cli/embedded-llm-vulkan   # 배포용
```

`target/release/n2md-gui [파일·폴더 ...]` 로 GUI, `target/release/n2md convert 문서.hwpx --output 결과.md` 로 CLI 를 실행한다.

## 빌드 프로필

`dist` 프로필은 `opt-level = "s"`, fat LTO, `codegen-units = 1` 이다. 내장 엔진 없이 잰 값(리눅스 x86_64, strip):

| 프로필 | CLI | GUI | 빌드 | 116쪽 PDF / HWP 예제 변환 |
|---|---|---|---|---|
| release (opt 3, thin LTO) | 34.2MB | 52.7MB | 약 2분 | 0.25초 / 0.76초 |
| release + fat LTO, cgu 1 | 30.2MB | 44.7MB | 약 14분 | 0.25초 / 0.95초 |
| **dist** (opt s, fat LTO, cgu 1) | 23.7MB | 35.5MB | 약 11분 | 0.21~0.32초 / 0.74~1.2초 |
| opt z, fat LTO, cgu 1 | 22.3MB | 33.3MB | 약 9분 | 0.24초 / 1.75초 |

크기 대부분은 rhwp 다(rhwp 단독 시험 바이너리 24MB).

내장 엔진을 넣으면 커진다.

| 빌드 | CLI | GUI |
|---|---|---|
| release, 내장 엔진 없음 | 34.7MB | 53.6MB |
| release, `embedded-llm` | 39.8MB | 58.8MB |
| release, `embedded-llm-vulkan` | 75.3MB | |
| dist, `embedded-llm-vulkan` (배포판) | 64.2MB | 76.3MB |

Vulkan 판이 큰 것은 셰이더가 바이너리에 들어가기 때문이다. 처음 빌드는 llama.cpp 때문에 CPU 판 약 6분, dist GPU 판 약 12분 걸렸다(12스레드).

## Vulkan 빌드

llama-cpp-sys-2 0.1.161 의 Vulkan 빌드는 `glslc` 외에 SPIRV-Headers 의 CMake 설정(`SPIRV-HeadersConfig.cmake`)을 찾는다. 배포판 꾸러미가 없으면 소스에서 설치한다.

```bash
git clone --depth 1 --branch vulkan-sdk-1.4.335.0 https://github.com/KhronosGroup/SPIRV-Headers.git
cmake -S SPIRV-Headers -B spv-build -DCMAKE_INSTALL_PREFIX=$HOME/.local/spirv -DSPIRV_HEADERS_ENABLE_TESTS=OFF
cmake --install spv-build
# 이름에 '-' 가 있어 export 로는 못 넘긴다. env 로 넘긴다
env "SPIRV-Headers_ROOT=$HOME/.local/spirv" CXXFLAGS="-I$HOME/.local/spirv/include" \
  cargo build --profile dist -p n2md-gui -p n2md-cli \
  --features n2md-gui/embedded-llm-vulkan,n2md-cli/embedded-llm-vulkan
```

- `CXXFLAGS` 가 필요한 이유: cmake 는 SPIRV-Headers 를 찾지만 그 헤더 경로를 ggml-vulkan 컴파일에 넘기지 않아 `spirv/unified1/spirv.hpp` 를 못 찾는다.
- cmake 설정이 한 번 실패하면 빌드 폴더(`<build-dir>/<profile>/build/llama-cpp-sys-2-*/out/build`)에 `Makefile` 없이 캐시만 남아 다음 빌드도 실패한다. 그 폴더를 지우고 다시 빌드한다.
- 실행에는 Vulkan 로더(`libvulkan.so.1`, Windows `vulkan-1.dll`)만 있으면 된다. GPU 가 없으면 CPU 로 돈다.

### 실측 (RTX 5060 Ti, Gemma 4 E2B Q3_K_M, 시험 문서 8개·17조각)

| 실행 | 시간 |
|---|---|
| GPU (release) | 22.4초. 그 바이너리의 첫 실행은 셰이더 준비로 174.7초 |
| GPU (dist AppImage) | 23.8초 / 22.7초 |
| 같은 바이너리 CPU 4스레드 (`N2MD_LLM_GPU_LAYERS=0`) | 67.4초 |
| Vulkan 장치 없음 (`VK_ICD_FILENAMES=/nonexistent.json`) | CPU 로 끝까지 동작 |

### 실측 (내장 그래픽 UHD 630, i3-10100 4코어 8스레드, 같은 모델, 751바이트 글 하나)

| 실행 | 시간 |
|---|---|
| 내장 그래픽 (Vulkan) | 118.7~120.1초 |
| CPU 4스레드 (기본 스레드 수) | 80.9~83.5초 |
| CPU 3스레드 | 85.5초 |
| CPU 8스레드 | 5분 안에 끝나지 않아 중단 |

찾은 GPU 가 모두 내장 그래픽이면 기본으로 CPU 를 쓴다. 잰 PC 는 한 대뿐이라 더 새로운 내장 그래픽에서는 GPU 가 빠를 수 있다. 그때는 `N2MD_LLM_GPU_LAYERS=999` 로 바꾼다. `N2MD_LLM_STATS=1` 이면 쓴 층 수(`gpu_layers`)를 출력한다.

## 패키징

| 대상 | 파일 | 상태 |
|---|---|---|
| Linux AppImage | `rust/packaging/build_appimage.sh` | 아래 |
| Flatpak | `rust/packaging/io.github.from104.n2md.yml` | 미리 빌드한 dist 바이너리를 넣는 매니페스트, tesseract 모듈 포함. tessdata sha256 은 `FILL_ME`. 빌드 시험 전 |
| Windows | `.github/workflows/rust-release.yml` (MSVC) | CI 에서 GPU 판 MSI |
| 데스크톱 항목 | `io.github.from104.n2md.desktop`, `.metainfo.xml`, `n2md.svg`(원본), `n2md.png`, `n2md.ico` | |

### Windows 런타임

- `rust/.cargo/config.toml` 이 MSVC 대상에 `crt-static` 과 `LLAMA_STATIC_CRT=1` 을 준다. 없으면 `VCRUNTIME140.dll`·`MSVCP140.dll` 이 필요해서 Visual C++ 재배포 패키지가 없는 PC 에서 0xC0000135 로 시작하지 못한다.
- CI 러너와 개발 PC 에는 런타임이 깔려 있어 실행 시험으로는 드러나지 않는다. 배포 빌드가 실행 파일에서 두 DLL 이름을 찾으면 실패하게 했다.
- cargo 는 실행 위치에서 `.cargo/config.toml` 을 찾으므로 `rust/` 안에서 빌드한다.

### AppImage

```bash
cd rust
APPIMAGE_RUNTIME=/경로/runtime-x86_64 packaging/build_appimage.sh
# → rust/dist/n2md-<버전>-x86_64.AppImage
```

- 런타임: [AppImage type2-runtime](https://github.com/AppImage/type2-runtime/releases) 의 `runtime-x86_64`. 없으면 `appimagetool` 을 쓴다.
- `FEATURES` 기본값이 GPU 판이다. `FEATURES=` (빈 값)이면 내장 엔진 없는 판, `SKIP_BUILD=1` 이면 이미 빌드한 바이너리로 묶기만 한다. `PROFILE` 기본 `dist`.
- `AppRun`: 첫 인자가 `convert`·`model-download`·`help`·`--help`·`--version` 이면 CLI, 아니면 GUI.
- 결과 46.4MB (zstd squashfs).

#### Vulkan 로더를 넣는 이유

- 원칙은 시스템 로더를 쓰는 것이다. 로더는 드라이버(ICD)를 찾아 붙이는 얇은 층이고 데스크톱 배포판에는 Mesa 와 함께 거의 늘 있다.
- 바이너리가 `libvulkan.so.1` 에 동적 링크되어 있어 로더가 아예 없으면 시작조차 못 한다(로더를 빈 파일로 가리면 `file too short`).
- 그래서 빌드 기계의 로더를 `usr/lib/vulkan-fallback/` 에 넣고 `AppRun` 은 `ldconfig -p` 의 x86-64 항목이 없거나 빈 파일일 때만 그 폴더를 `LD_LIBRARY_PATH` 에 더한다.
- 확인: `unshare -rm` 이름공간에서 시스템 로더를 `/dev/null` 로 가린 채 `AppRun` 으로 변환과 내장 엔진 다듬기가 성공했다.

#### X11 보조 라이브러리 예비본

- winit 은 X11 라이브러리를 실행 중에 dlopen 한다. 창 관리자만 깐 시스템이나 컨테이너에는 `libxkbcommon-x11.so.0`, `libxcb-xkb.so.1`, `libXcursor.so.1`, `libXfixes.so.3`, `libxkbcommon.so.0` 이 빠져 있기 쉽고, 하나라도 없으면 GUI 가 패닉으로 끝난다(0.2.0 Docker 시험에서 확인).
- 빌드 기계의 다섯 파일을 `usr/lib/x11-fallback/` 에 넣는다. Debian 계열이면 저작권 파일도 `usr/share/doc/n2md/x11-fallback/` 에 함께 넣는다. 모두 MIT/X11 라이선스다.
- `LD_LIBRARY_PATH` 는 시스템 경로보다 먼저 찾힌다. 그래서 라이브러리마다 폴더를 따로 두고(`x11-fallback/<이름>/<이름>`), `AppRun` 은 `ldconfig -p` 에 없는 것의 폴더만 더한다. 시스템에 있는 판은 그대로 쓴다. 쓰기 가능한 임시 폴더는 쓰지 않는다.
- `libxkbcommon` 과 `libxkbcommon-x11` 은 한쪽이라도 없으면 둘 다 예비본을 쓴다. `-x11` 이 `libxkbcommon` 의 내부 구조체를 그대로 쓰므로 판이 섞이면 segfault 로 죽는다(Fedora 44 의 1.13 과 Ubuntu 24.04 예비본에서 확인).
- GL·EGL 은 드라이버와 짝이 맞아야 하므로 넣지 않는다. GL 을 못 쓰면 Slint 가 소프트웨어 렌더러로 그린다.

### Windows

- CI 의 MSVC 빌드가 정식 경로다. llama-cpp-sys-2 의 Windows 분기는 `VULKAN_SDK/Lib/vulkan-1.lib` 를 링크하므로 Vulkan SDK 가 필요하다.
- MSI 에 VulkanRT 의 `vulkan-1.dll` 과 라이선스를 넣는다. GPU 드라이버가 없는 PC(가상 머신 등)에서도 실행되게 하려는 것이다. exe 폴더가 먼저 검색되므로 이 로더가 쓰이고 드라이버는 레지스트리에서 찾는다.
- 내장 엔진 없는 판은 리눅스에서 mingw-w64 로 크로스 빌드된다(`cargo build --profile dist --target x86_64-pc-windows-gnu`, GUI 30.0MB, CLI 21.7MB, Windows 시스템 DLL 만 씀). 실제 Windows 에서는 실행해 보지 않았다.

#### mingw 크로스 GPU 판 시도 (실패)

- `VULKAN_SDK` 를 흉내 낸 폴더(시스템 Vulkan 헤더, SPIRV-Headers, VulkanRT `vulkan-1.dll` 로 만든 가져오기 라이브러리, `glslc`)를 주면 cmake `FindVulkan` 이 교차 빌드의 find-root 제한 때문에 라이브러리를 못 찾는다.
- cmake 툴체인 파일(`CMAKE_TOOLCHAIN_FILE_x86_64_pc_windows_gnu`)로 `Vulkan_LIBRARY` 를 직접 주면 llama.cpp 와 셰이더까지 컴파일되지만 최종 링크에서 ggml 심볼(`ggml_add` 등)을 못 찾는다.
- 그래서 Windows GPU 판은 CI 의 MSVC 빌드에 맡긴다.

## 릴리스 (CI)

`.github/workflows/rust-release.yml`

- 실행 조건: 태그 `v*`(옛 이름 `rust-v*` 도) push, 수동 실행(`workflow_dispatch`), `rust/`·워크플로를 바꾼 PR.
- Linux (ubuntu-22.04): 시스템 의존성 → Vulkan SDK 1.4.335.0 tarball → SPIRV-Headers(`vulkan-sdk-1.4.335.0` 태그) → AppImage 런타임 → `packaging/build_appimage.sh`.
- Windows (windows-latest): Vulkan SDK 설치판(무인 설치) → VulkanRT 구성 요소 zip → SPIRV-Headers → MSVC 환경·Ninja → `cargo build --profile dist` GPU 판 → WiX 3 로 MSI(`packaging/n2md.wxs`: `n2md-gui.exe`, `n2md.exe`, `vulkan-1.dll`, 라이선스 파일, 시작 메뉴 바로 가기, 시스템 PATH) → 러너에서 무인 설치·`n2md --version`·제거 시험. `UpgradeCode` 와 컴포넌트 GUID 는 바꾸지 않는다. `n2md-gui.exe` 에는 `n2md-gui/build.rs` 가 `winresource` 로 아이콘(`packaging/n2md.ico`)을 넣는다.
- release (태그일 때만): 두 산출물을 받아 `SHA256SUMS` 를 만들고 `CHANGELOG.md` 의 `## [<버전>]` 절을 본문으로 초안 릴리스를 만든다. 태그 버전과 `rust/Cargo.toml` 버전이 다르거나 CHANGELOG 에 그 절이 없으면 실패한다.
- 태그가 아닌 실행의 산출물은 Actions artifact 로만 남는다.

릴리스 절차:

1. `rust/Cargo.toml` 의 워크스페이스 버전과 `rust/packaging/io.github.from104.n2md.metainfo.xml` 의 `<release>` 를 올리고 `cargo update -w` 로 `Cargo.lock` 을 맞춘다.
2. 의존성이 바뀌었으면 `THIRD_PARTY_LICENSES.html` 을 다시 만든다(아래).
3. `CHANGELOG.md` 에 `## [<버전>] <날짜>` 절을 쓰고 커밋한다.
4. `git tag v<버전> && git push origin v<버전>`.
5. Actions 가 끝나면 초안 릴리스의 AppImage 와 MSI 를 받아 `sha256sum -c SHA256SUMS` 로 확인하고 실행해 본 뒤 게시한다.

## 라이선스 목록

```bash
cd rust
cargo about generate about.hbs -o THIRD_PARTY_LICENSES.html
```

`about.toml` 의 허용 목록은 MIT·Apache·BSD·ISC·Zlib·MPL-2.0 등 허용적 라이선스다(AGPL·GPL 없음). Slint 크레이트는 크레이트 안에 라이선스 파일이 없어 목록에서 빠지므로 `packaging/LICENSE-Slint-Royalty-free-2.0.md` 를 함께 배포하고 GUI "정보" 화면에 `AboutSlint` 를 표시한다(Slint 라이선스 2(a)). llama.cpp 는 `embedded-llm` 기능에서만 들어가며 MIT 다.
