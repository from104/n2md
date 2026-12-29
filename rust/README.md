# n2md Rust 워크스페이스

| 크레이트 | 바이너리 | 내용 |
|---|---|---|
| `n2md-core` | | 변환기, LLM 다듬기, 내장 엔진, 모델 받기 |
| `n2md-gui` | `n2md-gui` | Slint GUI |
| `n2md-cli` | `n2md` | `convert`, `model-download` |

```bash
cargo build --release
target/release/n2md-gui
target/release/n2md convert 문서.hwpx --output 결과.md
```

배포판(GPU 내장 엔진판) 빌드는 SPIRV-Headers 가 더 필요하다. 문서:

- 사용 안내: [../docs/usage.md](../docs/usage.md)
- 구조: [../docs/architecture.md](../docs/architecture.md)
- 빌드·패키징: [../docs/building.md](../docs/building.md)
- 테스트·검증: [../docs/testing.md](../docs/testing.md)
- 릴리스: [../docs/releasing.md](../docs/releasing.md)
- Python 판 비교와 실측: [COMPARE.md](COMPARE.md)
