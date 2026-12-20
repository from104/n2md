# rust-dnd-test

Slint(Rust) 에서 OS 파일 매니저의 파일 드롭을 받는지 확인하는 최소 앱.
`slint::winit_030::WinitWindowAccessor::on_winit_window_event` 로 winit 의
`WindowEvent::HoveredFile` / `DroppedFile` 을 가로채 창과 stderr 에 표시한다.

```bash
cargo build --release          # slint 1.19.1, winit 0.30.13
WAYLAND_DISPLAY= target/release/rust-dnd-test   # X11(Xwayland) 강제
```

- 빌드: 의존성 포함 첫 빌드 약 139초 + 릴리스(thin LTO) 78초, 바이너리 20MB (strip)
- winit 0.30.13 의 `DroppedFile` 발생 위치: `platform_impl/{linux/x11, windows, macos}` 뿐. Wayland 백엔드에는 드래그앤드롭 구현이 없다
- 따라서 리눅스에서는 X11(Xwayland) 로 띄워야 드롭을 받는다. Windows 는 `drop_handler.rs`(OLE IDropTarget) 로 지원
- 실측: X11(Xwayland) 에서 한글 경로 드롭 수신 성공, Wayland 네이티브 실패 (SLINT_PROTOTYPE.md 참고)
