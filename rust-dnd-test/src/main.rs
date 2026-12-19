//! Slint(Rust) 외부 파일 드롭 수신 시험.
//! winit 의 WindowEvent::HoveredFile / DroppedFile 을 가로채 UI 와 stderr 에 표시한다.
use slint::Model;
use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};

slint::slint! {
    import { ListView } from "std-widgets.slint";
    export component Main inherits Window {
        title: "rust-dnd-test";
        preferred-width: 980px;
        preferred-height: 720px;
        in property <string> status: "파일을 끌어다 놓으세요";
        in property <bool> hovering;
        in property <[string]> dropped;
        Rectangle {
            background: hovering ? #2a2a5a : #16161f;
            VerticalLayout {
                padding: 24px;
                spacing: 12px;
                Text { text: status; color: white; font-size: 22px; }
                ListView {
                    for p in dropped: Text { text: p; color: #a0e0a0; font-size: 16px; height: 24px; }
                }
            }
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = Main::new()?;
    let files = std::rc::Rc::new(slint::VecModel::<slint::SharedString>::default());
    ui.set_dropped(files.clone().into());
    let weak = ui.as_weak();
    ui.window().on_winit_window_event(move |_w, ev| {
        let ui = weak.unwrap();
        match ev {
            WindowEvent::HoveredFile(p) => {
                eprintln!("[dnd] hovered {}", p.display());
                ui.set_hovering(true);
                ui.set_status(format!("끌어오는 중: {}", p.display()).into());
            }
            WindowEvent::HoveredFileCancelled => {
                eprintln!("[dnd] hover cancelled");
                ui.set_hovering(false);
            }
            WindowEvent::DroppedFile(p) => {
                eprintln!("[dnd] dropped {}", p.display());
                ui.set_hovering(false);
                files.push(p.display().to_string().into());
                ui.set_status(format!("받은 파일 {}개", files.row_count()).into());
            }
            _ => {}
        }
        EventResult::Propagate
    });
    ui.run()
}
