//! n2md GUI (Rust + Slint). gui_qt.py 화면을 옮긴 것이다.
//!
//! - 변환은 백그라운드 스레드에서 돌리고, 화면 갱신은 `slint::invoke_from_event_loop` 로만 한다.
//! - 파일 드롭은 winit 의 `WindowEvent::DroppedFile` 을 직접 받는다. winit 0.30 은 Wayland 에서
//!   드롭을 지원하지 않으므로 리눅스에서는 시작할 때 X11(Xwayland) 로 띄운다 (`N2MD_WAYLAND=1` 이면 그대로).
//!
//! 검증용 환경변수: `N2MD_THEME=dark|light`, `N2MD_PAGE=1|2`(폴더·정보 페이지로 시작),
//! `N2MD_AUTOSTART=single|folder`(시작 직후 변환), `model-ask|model-get`(모델 받기 확인 화면, 바로 받기), `N2MD_SUBFOLDERS=1`(하위 폴더 포함), `N2MD_DEBUG=1`(드롭 이벤트 stderr 출력).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

slint::include_modules!();

use std::cell::{OnceCell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use n2md_core::apikey::{KeySource, OPENROUTER as OPENROUTER_KEY};
use n2md_core::convert::llm::{
    DEFAULT_MODEL as GEMINI_DEFAULT, OLD_DEFAULT_MODEL, OPENROUTER_MODELS, OPENROUTER_PREFIX,
};
use n2md_core::{
    ConvertOptions, SUPPORTED_EXTENSIONS, collect_files, convert_file, python, truncate_path,
};
use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel, Weak};

const MAX_PATH_DISPLAY: usize = 50;
const MAX_LOG_LINES: usize = 5000;

const ST_PLAIN: i32 = 0;
const ST_BUSY: i32 = 1;
const ST_OK: i32 = 2;
const ST_WARN: i32 = 3;
const ST_ERR: i32 = 4;

const ROW_PENDING: i32 = 0;
const ROW_DONE: i32 = 1;
const ROW_ERROR: i32 = 2;
const ROW_PARTIAL: i32 = 3;

#[derive(Clone)]
struct State {
    single: Rc<VecModel<Item>>,
    folder: Rc<VecModel<Item>>,
    exts: Rc<VecModel<ExtItem>>,
    log: Rc<VecModel<SharedString>>,
    /// 다듬기를 쓸 수 없어 보류한 변환 (폴더 일괄인지, 대상)
    held: Rc<RefCell<Option<(bool, Scope)>>>,
}

/// 변환 대상
#[derive(Clone, Debug, PartialEq)]
enum Scope {
    /// 대기 중인 항목. 대기 중인 항목이 없으면 목록 전체를 다시 변환한다
    Auto,
    /// 끝난 항목까지 목록 전체
    All,
    /// 한 줄만
    One(String),
}

/// `scope` 에 드는 항목의 경로. 목록 순서를 지킨다.
fn targets(model: &VecModel<Item>, scope: &Scope) -> Vec<String> {
    let all = *scope == Scope::All || (*scope == Scope::Auto && !has_pending(model));
    model
        .iter()
        .filter(|r| match scope {
            Scope::One(p) => r.path == p.as_str(),
            _ => all || r.status == ROW_PENDING,
        })
        .map(|r| r.path.to_string())
        .collect()
}

/// 끝난 항목을 대기로 되돌린다.
fn reset_rows(model: &VecModel<Item>, paths: &[String]) {
    for path in paths {
        update_row(model, path, |r| {
            if r.status != ROW_PENDING {
                r.status = ROW_PENDING;
                r.badge = SharedString::new();
                r.out = SharedString::new();
            }
        });
    }
}

thread_local! {
    static STATE: OnceCell<State> = const { OnceCell::new() };
}

fn st() -> State {
    STATE.with(|s| s.get().expect("상태 초기화 전").clone())
}

fn debug(msg: &str) {
    if std::env::var_os("N2MD_DEBUG").is_some() {
        eprintln!("[n2md] {msg}");
    }
}

// ── 시작 환경 ────────────────────────────────────────────────

/// 리눅스 Wayland 세션이면 X11 로 띄운다. 반환값: 파일 드롭을 받을 수 있는지.
fn choose_backend() -> bool {
    #[cfg(target_os = "linux")]
    {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let x11 = std::env::var_os("DISPLAY").is_some();
        if wayland {
            if std::env::var_os("N2MD_WAYLAND").is_none() && x11 {
                // SAFETY: 다른 스레드를 만들기 전, main 첫머리에서만 호출한다.
                unsafe { std::env::remove_var("WAYLAND_DISPLAY") };
                return true;
            }
            return false;
        }
    }
    true
}

fn run_quiet(program: &str, args: &[&str]) -> Option<String> {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd
        .args(args)
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// 시스템 다크 모드 감지 (gui_qt.py 와 같이 감지 실패 시 다크).
fn detect_dark() -> bool {
    if let Ok(t) = std::env::var("N2MD_THEME") {
        return t != "light";
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(s) = run_quiet(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "color-scheme"],
        ) {
            if s.contains("dark") {
                return true;
            }
            if s.contains("light") {
                return false;
            }
        }
        if let Some(s) = run_quiet(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "gtk-theme"],
        ) {
            return s.to_lowercase().contains("dark");
        }
    }
    #[cfg(windows)]
    {
        if let Some(s) = run_quiet(
            "reg",
            &[
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ],
        ) {
            return !s.contains("0x1");
        }
    }
    #[cfg(target_os = "macos")]
    {
        return run_quiet("defaults", &["read", "-g", "AppleInterfaceStyle"])
            .is_some_and(|s| s.contains("Dark"));
    }
    #[allow(unreachable_code)]
    true
}

/// 화면 글꼴(Noto Sans KR)이 없는 Linux 에서 대신 쓸 한글 글꼴. 앞의 것부터 찾는다.
#[cfg(target_os = "linux")]
const KOREAN_FONTS: &[&str] = &[
    "Noto Sans KR",
    "Noto Sans CJK KR",
    "Source Han Sans KR",
    "Source Han Sans K",
    "Pretendard",
    "NanumGothic",
    "NanumBarunGothic",
    "NanumSquare",
    "UnDotum",
    "Baekmuk Gulim",
];

/// 한글 글꼴을 기본 글꼴 목록 맨 앞에 둔다.
/// 글꼴 엔진은 자모만 있는 글꼴도 한글을 그릴 수 있다고 본다. Fedora 의 Droid Sans Fallback 이
/// 그런 글꼴이라 그대로 두면 받침 없는 글자가 "ㅍㅏ일"처럼 풀린다.
#[cfg(target_os = "linux")]
fn prefer_korean_font() {
    use slint::fontique_012::{fontique::GenericFamily, shared_collection};
    let mut fonts = shared_collection();
    let Some(ko) = KOREAN_FONTS.iter().find_map(|n| fonts.family_id(n)) else {
        return;
    };
    for generic in [GenericFamily::SystemUi, GenericFamily::SansSerif] {
        let rest: Vec<_> = fonts
            .generic_families(generic)
            .filter(|f| *f != ko)
            .collect();
        fonts.set_generic_families(generic, std::iter::once(ko).chain(rest));
    }
}

fn mono_font() -> &'static str {
    if cfg!(windows) {
        "Consolas"
    } else if cfg!(target_os = "macos") {
        "Menlo"
    } else {
        // "monospace" 별칭은 Slint 글꼴 선택에서 풀리지 않는다. 한글 고정폭 글꼴을 직접 지정한다.
        "Noto Sans Mono CJK KR"
    }
}

// ── 목록 ────────────────────────────────────────────────────

fn make_item(path: &Path) -> Item {
    let p = path.to_string_lossy();
    Item {
        path: p.as_ref().into(),
        display: truncate_path(&p, MAX_PATH_DISPLAY).into(),
        status: ROW_PENDING,
        badge: SharedString::new(),
        out: SharedString::new(),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// 저장 위치를 상대 경로로 적었어도 나중에 열 수 있게 절대 경로로 바꾼다.
fn absolute(path: &Path) -> SharedString {
    std::path::absolute(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .as_ref()
        .into()
}

fn count_text(model: &VecModel<Item>) -> SharedString {
    let n = model.row_count();
    let done = model
        .iter()
        .filter(|r| r.status == ROW_DONE || r.status == ROW_PARTIAL)
        .count();
    if done > 0 {
        format!("{n}개 항목 (완료: {done})")
    } else {
        format!("{n}개 항목")
    }
    .into()
}

fn refresh_counts(ui: &AppWindow) {
    let s = st();
    ui.set_single_count(count_text(&s.single));
    ui.set_folder_count(count_text(&s.folder));
    let ran = |m: &VecModel<Item>| m.iter().filter(|r| r.status != ROW_PENDING).count() as i32;
    ui.set_single_ran(ran(&s.single));
    ui.set_folder_ran(ran(&s.folder));
}

fn find_row(model: &VecModel<Item>, path: &str) -> Option<usize> {
    model.iter().position(|r| r.path == path)
}

fn update_row(model: &VecModel<Item>, path: &str, f: impl FnOnce(&mut Item)) {
    if let Some(i) = find_row(model, path) {
        let mut row = model.row_data(i).unwrap();
        f(&mut row);
        model.set_row_data(i, row);
    }
}

/// 이미 변환한 파일을 다시 넣으면 대기로 되돌린다.
fn add_single(ui: &AppWindow, paths: Vec<PathBuf>) {
    let s = st();
    for p in paths.into_iter().filter(|p| p.is_file()) {
        let path = p.to_string_lossy();
        if find_row(&s.single, &path).is_none() {
            s.single.push(make_item(&p));
        } else {
            reset_rows(&s.single, &[path.into_owned()]);
        }
    }
    refresh_counts(ui);
}

/// 폴더는 그대로, 파일은 상위 폴더로 바꿔 넣는다. 이미 변환한 폴더는 대기로 되돌린다.
fn add_folders(ui: &AppWindow, paths: Vec<PathBuf>) {
    let s = st();
    for p in paths {
        let dir = if p.is_dir() {
            p
        } else if p.is_file() {
            match p.parent() {
                Some(d) => d.to_path_buf(),
                None => continue,
            }
        } else {
            continue;
        };
        let path = dir.to_string_lossy();
        if find_row(&s.folder, &path).is_none() {
            s.folder.push(make_item(&dir));
        } else {
            reset_rows(&s.folder, &[path.into_owned()]);
        }
    }
    rescan_folders(ui);
}

fn selected_exts() -> Vec<String> {
    st().exts
        .iter()
        .filter(|e| e.checked)
        .map(|e| e.name.to_string())
        .collect()
}

/// 옵션 행에 보일 확장자 칩: 고른 것 앞 8개와 나머지 개수.
const EXT_CHIPS: usize = 8;
fn refresh_ext_summary(ui: &AppWindow, exts: &[String]) {
    let shown: Vec<SharedString> = exts.iter().take(EXT_CHIPS).map(|e| e.into()).collect();
    ui.set_ext_chips(ModelRc::new(VecModel::from(shown)));
    ui.set_ext_more(exts.len().saturating_sub(EXT_CHIPS) as i32);
}

/// 대기 중인 폴더마다 변환 대상 파일 수를 배지에 표시한다.
fn rescan_folders(ui: &AppWindow) {
    let s = st();
    let exts = selected_exts();
    refresh_ext_summary(ui, &exts);
    let recursive = ui.get_include_subfolders();
    for i in 0..s.folder.row_count() {
        let mut row = s.folder.row_data(i).unwrap();
        if row.status != ROW_PENDING {
            continue;
        }
        let dir = PathBuf::from(row.path.as_str());
        if !dir.is_dir() {
            continue;
        }
        let n = collect_files(&dir, &exts, recursive).len();
        row.badge = if n > 0 {
            format!("{n}개 파일")
        } else {
            "파일 없음".into()
        }
        .into();
        s.folder.set_row_data(i, row);
    }
    refresh_counts(ui);
}

fn remove_row(ui: &AppWindow, model: &VecModel<Item>, path: &str) {
    if let Some(i) = find_row(model, path) {
        model.remove(i);
    }
    refresh_counts(ui);
}

// ── 로그·상태 ────────────────────────────────────────────────

fn log(ui: &AppWindow, msg: &str) {
    let l = st().log;
    for line in msg.split('\n') {
        l.push(line.into());
    }
    while l.row_count() > MAX_LOG_LINES {
        l.remove(0);
    }
    ui.set_log_tick(ui.get_log_tick().wrapping_add(1));
}

fn set_status(ui: &AppWindow, text: &str, kind: i32) {
    ui.set_status_text(text.into());
    ui.set_status_kind(kind);
}

/// 작업 스레드 → UI 스레드 메시지
enum Msg {
    /// 지금 쓰는 OpenRouter 키의 출처와, 저장·지우기 뒤에 보일 상태 글
    Key(KeySource, Option<(&'static str, i32)>),
    Log(String),
    Progress(f32),
    Status(String, i32),
    /// 원본 경로, 저장한 파일
    FileDone(String, PathBuf),
    FileError(String, String),
    /// 폴더 경로, 성공 수, 전체 수, 저장한 폴더
    FolderDone(String, usize, usize, PathBuf),
    Converting(bool),
    AddSingle(Vec<PathBuf>),
    AddFolders(Vec<PathBuf>),
    SingleOutput(String),
    FolderOutput(String),
    /// 모델 받기 진행 (0~1, 설명)
    Dl(f32, String),
    /// 모델 받기 끝 (성공하면 경로)
    DlDone(Result<String, String>),
    /// 다듬기 준비 확인 끝 (폴더 일괄인지, 대상, 쓸 수 없으면 까닭)
    LlmChecked(bool, Scope, Option<String>),
}

fn apply(ui: &AppWindow, m: Msg) {
    let s = st();
    match m {
        Msg::Log(t) => log(ui, &t),
        Msg::Dl(v, t) => {
            ui.set_dl_value(v);
            ui.set_dl_text(t.into());
        }
        Msg::Key(source, note) => {
            ui.set_openrouter_key_busy(false);
            ui.set_openrouter_key_state(match source {
                KeySource::Missing => 0,
                KeySource::Saved => 1,
                KeySource::Session => 2,
                KeySource::Env => 3,
            });
            if let Some((text, kind)) = note {
                set_status(ui, text, kind);
            }
        }
        Msg::LlmChecked(folder, scope, problem) => {
            ui.set_converting(false);
            match problem {
                None => run(ui, Poster(ui.as_weak()), folder, &scope, true),
                Some(e) => {
                    *s.held.borrow_mut() = Some((folder, scope));
                    log(ui, &format!("변환 보류 - LLM 다듬기를 쓸 수 없음: {e}"));
                    ui.set_llm_notice(e.into());
                    set_status(ui, "LLM 다듬기를 쓸 수 없어 변환을 시작하지 않음", ST_WARN);
                }
            }
        }
        Msg::DlDone(r) => {
            ui.set_dl_state(0);
            match r {
                Ok(p) => {
                    log(ui, &format!("모델 받기 완료: {p}"));
                    ui.set_gguf_found(p.into());
                    ui.set_llm_notice("".into());
                    set_status(ui, "모델 받기 완료", ST_OK);
                }
                Err(e) => {
                    log(ui, &format!("모델 받기 실패: {e}"));
                    set_status(ui, &format!("모델 받기 실패: {e}"), ST_WARN);
                }
            }
        }
        Msg::Progress(v) => ui.set_progress(v),
        Msg::Status(t, k) => set_status(ui, &t, k),
        Msg::FileDone(p, out) => {
            let name = file_name(&out);
            update_row(&s.single, &p, |r| {
                r.status = ROW_DONE;
                r.out = absolute(&out);
                r.badge = if name.is_empty() {
                    "완료".into()
                } else {
                    name.into()
                };
            });
            refresh_counts(ui);
        }
        Msg::FileError(p, err) => {
            update_row(&s.single, &p, |r| {
                let short: String = if err.chars().count() > 30 {
                    format!("{}...", err.chars().take(30).collect::<String>())
                } else {
                    err.clone()
                };
                r.status = ROW_ERROR;
                r.badge = short.into();
            });
            refresh_counts(ui);
        }
        Msg::FolderDone(p, ok, total, out) => {
            update_row(&s.folder, &p, |r| {
                if ok > 0 {
                    r.out = absolute(&out);
                }
                if ok == total {
                    r.status = ROW_DONE;
                    r.badge = format!("{ok}/{total} 성공").into();
                } else {
                    r.status = ROW_PARTIAL;
                    r.badge = format!("{ok}/{total} 성공").into();
                }
            });
            refresh_counts(ui);
        }
        Msg::Converting(on) => ui.set_converting(on),
        Msg::AddSingle(v) => add_single(ui, v),
        Msg::AddFolders(v) => add_folders(ui, v),
        Msg::SingleOutput(p) => ui.set_single_output(p.into()),
        Msg::FolderOutput(p) => ui.set_folder_output(p.into()),
    }
}

#[derive(Clone)]
struct Poster(Weak<AppWindow>);

impl Poster {
    fn send(&self, m: Msg) {
        let w = self.0.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(ui) = w.upgrade() {
                apply(&ui, m);
            }
        });
    }
}

// ── 대화상자 (별도 스레드) ────────────────────────────────────

fn pick_files(p: Poster) {
    std::thread::spawn(move || {
        let exts: Vec<&str> = SUPPORTED_EXTENSIONS.iter().map(|e| &e[1..]).collect();
        if let Some(files) = rfd::FileDialog::new()
            .set_title("변환할 문서 파일 선택")
            .add_filter("지원하는 모든 파일", &exts)
            .add_filter("모든 파일", &["*"])
            .pick_files()
        {
            p.send(Msg::AddSingle(files));
        }
    });
}

fn pick_folder(p: Poster, title: &'static str, make: fn(PathBuf) -> Msg) {
    std::thread::spawn(move || {
        if let Some(d) = rfd::FileDialog::new().set_title(title).pick_folder() {
            p.send(make(d));
        }
    });
}

// ── 변환 ────────────────────────────────────────────────────

const RULE: &str = "────────────────────────────────────────";

// ── LLM 다듬기 설정 ─────────────────────────────────────────
// 사용자 설정 파일에 저장한다. API 키는 저장하지 않는다 (환경변수만 쓴다).

fn settings_path() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.map(|b| b.join("n2md").join("settings.json"))
}

/// OpenRouter 키 작업을 스레드에서 한다. 보안 저장소가 잠금 해제 창을 띄우고 기다릴 수 있다.
fn key_task(
    ui: &AppWindow,
    p: Poster,
    f: impl FnOnce() -> Option<(&'static str, i32)> + Send + 'static,
) {
    ui.set_openrouter_key_busy(true);
    std::thread::spawn(move || {
        let note = f();
        p.send(Msg::Key(OPENROUTER_KEY.source(), note));
    });
}

fn save_key(ui: &AppWindow, p: Poster) {
    // 넣은 키는 화면에 남기지 않는다
    let key = ui.get_openrouter_key_input();
    ui.set_openrouter_key_input("".into());
    key_task(ui, p, move || {
        Some(match OPENROUTER_KEY.save(&key) {
            Ok(KeySource::Saved) => ("OpenRouter 키를 보안 저장소에 저장함", ST_OK),
            Ok(_) => (
                "보안 저장소를 쓸 수 없어 OpenRouter 키를 이번 실행에만 씀",
                ST_WARN,
            ),
            Err(e) => (e, ST_ERR),
        })
    });
}

fn delete_key(ui: &AppWindow, p: Poster) {
    key_task(ui, p, || {
        Some(match OPENROUTER_KEY.delete() {
            Ok(()) => ("저장한 OpenRouter 키를 지움", ST_OK),
            Err(e) => (e, ST_ERR),
        })
    });
}

fn load_settings(ui: &AppWindow) {
    ui.set_embedded_available(cfg!(feature = "embedded-llm"));
    // 기본 엔진은 내장 엔진(화면 초깃값 2). 내장 엔진이 없는 빌드만 로컬 서버로 둔다
    if !cfg!(feature = "embedded-llm") {
        ui.set_llm_backend(0);
    }
    if cfg!(feature = "embedded-llm")
        && let Some(p) = n2md_core::convert::embedded::find_model("embedded")
    {
        ui.set_gguf_found(p.to_string_lossy().as_ref().into());
    }
    ui.set_gemini_key_ok(std::env::var("GEMINI_API_KEY").is_ok_and(|k| !k.trim().is_empty()));
    let presets: Vec<OrModel> = OPENROUTER_MODELS
        .iter()
        .map(|m| OrModel {
            label: m.label.into(),
            id: m.id.into(),
        })
        .collect();
    ui.set_openrouter_model(presets[0].id.clone());
    ui.set_openrouter_models(ModelRc::new(VecModel::from(presets)));
    let Some(v) = settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    else {
        return;
    };
    let llm = &v["llm"];
    if let Some(b) = llm["enabled"].as_bool() {
        ui.set_llm_enabled(b);
    }
    if let Some(b) = llm["backend"].as_str() {
        // 0.2.0 은 쓰지 않아도 기본값 "local" 을 저장했다. 다듬기를 켠 적 없고
        // 서버 설정이 그때 기본값 그대로면 고른 것이 아니므로 새 기본값을 쓴다.
        let old_default = b == "local"
            && llm["enabled"].as_bool() == Some(false)
            && llm["url"].as_str() == Some("http://localhost:11434/v1")
            && llm["model"].as_str() == Some("gemma4:e2b");
        ui.set_llm_backend(match b {
            "gemini" => 1,
            "openrouter" => 3,
            "embedded" if cfg!(feature = "embedded-llm") => 2,
            _ if old_default && cfg!(feature = "embedded-llm") => 2,
            _ => 0,
        });
    }
    if let Some(t) = llm["gguf"].as_str() {
        ui.set_llm_gguf(t.into());
    }
    let text = |k: &str| {
        llm[k]
            .as_str()
            .filter(|t| !t.trim().is_empty())
            .map(SharedString::from)
    };
    if let Some(t) = text("url") {
        ui.set_llm_url(t);
    }
    if let Some(t) = text("model") {
        ui.set_llm_model(t);
    }
    // 0.2.0 은 고르지 않아도 그때 기본값을 저장했다
    if let Some(t) = text("gemini_model").filter(|t| t.trim() != OLD_DEFAULT_MODEL) {
        ui.set_gemini_model(t);
    }
    if let Some(t) = text("openrouter_model") {
        ui.set_openrouter_custom(!OPENROUTER_MODELS.iter().any(|m| m.id == t.as_str()));
        ui.set_openrouter_model(t);
    }
}

fn save_settings(ui: &AppWindow) {
    let Some(path) = settings_path() else { return };
    let v = serde_json::json!({
        "llm": {
            "enabled": ui.get_llm_enabled(),
            "backend": match ui.get_llm_backend() { 1 => "gemini", 2 => "embedded", 3 => "openrouter", _ => "local" },
            "gguf": ui.get_llm_gguf().trim(),
            "url": ui.get_llm_url().trim(),
            "model": ui.get_llm_model().trim(),
            "gemini_model": ui.get_gemini_model().trim(),
            "openrouter_model": ui.get_openrouter_model().trim(),
        }
    });
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(t) = serde_json::to_string_pretty(&v) {
        let _ = std::fs::write(&path, t);
    }
}

/// 화면에서 고른 엔진의 모델 이름과 서버 주소. 다듬기를 껐으면 None.
fn llm_target(ui: &AppWindow) -> Option<(String, Option<String>)> {
    if !ui.get_llm_enabled() {
        return None;
    }
    let or = |t: SharedString, default: &str| {
        let t = t.trim();
        if t.is_empty() { default } else { t }.to_string()
    };
    Some(match ui.get_llm_backend() {
        2 => (or(ui.get_llm_gguf(), "embedded"), None),
        1 => {
            let m = or(ui.get_gemini_model(), GEMINI_DEFAULT);
            let ok = m.to_ascii_lowercase().starts_with("gemini");
            (if ok { m } else { GEMINI_DEFAULT.into() }, None)
        }
        3 => {
            let id = or(ui.get_openrouter_model(), OPENROUTER_MODELS[0].id);
            (format!("{OPENROUTER_PREFIX}{id}"), None)
        }
        _ => {
            let url = ui.get_llm_url().trim().to_string();
            (
                or(ui.get_llm_model(), "local"),
                (!url.is_empty()).then_some(url),
            )
        }
    })
}

fn has_pending(m: &VecModel<Item>) -> bool {
    m.iter().any(|r| r.status == ROW_PENDING)
}

/// 변환을 시작한다. 변환할 것이 없으면 확인을 건너뛰고 안내만 띄운다.
fn start(ui: &AppWindow, p: Poster, folder: bool, scope: Scope) {
    let s = st();
    let model = if folder { &s.folder } else { &s.single };
    if targets(model, &scope).is_empty() || (folder && selected_exts().is_empty()) {
        run(ui, p, folder, &scope, true);
    } else {
        check_then_run(ui, p, folder, scope);
    }
}

fn run(ui: &AppWindow, p: Poster, folder: bool, scope: &Scope, polish: bool) {
    if folder {
        run_folder(ui, p, scope, polish);
    } else {
        run_single(ui, p, scope, polish);
    }
}

/// 다듬기를 켰으면 엔진을 쓸 수 있는지 먼저 확인하고 변환을 시작한다.
/// 서버 확인은 몇 초 걸릴 수 있어 작업 스레드에서 한다. 결과는 `Msg::LlmChecked` 로 온다.
fn check_then_run(ui: &AppWindow, p: Poster, folder: bool, scope: Scope) {
    if ui.get_converting() {
        return;
    }
    ui.set_llm_notice("".into());
    let Some((model, url)) = llm_target(ui) else {
        run(ui, p, folder, &scope, true);
        return;
    };
    ui.set_converting(true);
    set_status(ui, "LLM 다듬기 준비 확인 중...", ST_BUSY);
    std::thread::spawn(move || {
        let problem = n2md_core::convert::llm::preflight(&model, url.as_deref());
        p.send(Msg::LlmChecked(folder, scope, problem));
    });
}

/// 화면 설정으로 변환 옵션을 만들고, 다듬기를 켰으면 로그에 남긴다.
/// `polish` 가 거짓이면 이번 변환만 다듬지 않는다.
fn llm_options(ui: &AppWindow, polish: bool) -> ConvertOptions {
    save_settings(ui);
    let Some((model, llm_url)) = llm_target(ui).filter(|_| polish) else {
        return ConvertOptions {
            warnings: Some(Default::default()),
            ..Default::default()
        };
    };
    let shown = match ui.get_llm_backend() {
        2 => {
            // 앱을 켠 뒤에 받은 모델도 보이게 다시 찾는다
            let found = n2md_core::convert::embedded::find_model(&model)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            if model == "embedded" {
                ui.set_gguf_found(found.as_str().into());
            }
            format!("내장 엔진 ({found})")
        }
        1 => format!("Gemini ({model})"),
        3 => format!(
            "OpenRouter ({})",
            model.strip_prefix(OPENROUTER_PREFIX).unwrap_or(&model)
        ),
        _ => format!("로컬 {} ({model})", llm_url.as_deref().unwrap_or("")),
    };
    log(ui, &format!("LLM 다듬기: {shown}"));
    ConvertOptions {
        model: Some(model),
        llm_url,
        warnings: Some(Default::default()),
    }
}

/// 변환 중 모인 경고(다듬기, OCR)를 로그로 보낸다.
fn drain_warnings(opts: &ConvertOptions, p: &Poster, indent: &str) -> usize {
    let Some(sink) = &opts.warnings else { return 0 };
    let mut sink = sink.lock().unwrap();
    let n = sink.len();
    for w in sink.drain(..) {
        p.send(Msg::Log(format!("{indent}경고: {w}")));
    }
    n
}

/// 변환이 끝난 뒤의 상태 줄. 다듬지 못했거나 글자를 읽지 못한 파일이 있으면 성공으로만 보이지 않게 함께 알린다.
fn done_status(head: &str, ok: usize, total: usize, warned: usize) -> Msg {
    let kind = if ok == 0 && total > 0 {
        ST_ERR
    } else if ok < total || warned > 0 {
        ST_WARN
    } else {
        ST_OK
    };
    let mut text = format!("{head} - 성공: {ok}/{total}");
    if warned > 0 {
        text += &format!(", 경고 {warned}건 (로그 참고)");
    }
    Msg::Status(text, kind)
}

// ── 내장 엔진 모델 받기 ───────────────────────────────────

static DL_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn gb(b: u64) -> String {
    format!("{:.2}GB", b as f64 / 1e9)
}

/// 받기 전 확인 문구를 띄운다. 이미 있으면 받지 않는다.
fn dl_ask(ui: &AppWindow) {
    use n2md_core::convert::embedded::{
        DEFAULT_MODEL as M, existing_model, free_space, models_dir,
    };
    if let Some(p) = existing_model(&M) {
        let p = p.to_string_lossy().into_owned();
        log(ui, &format!("{} 은 이미 있다: {p}", M.title));
        ui.set_gguf_found(p.into());
        set_status(ui, "모델이 이미 있어 받지 않음", ST_OK);
        return;
    }
    let Some(dir) = models_dir() else {
        set_status(ui, "모델 폴더를 정하지 못함", ST_WARN);
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    let free = free_space(&dir)
        .map(gb)
        .unwrap_or_else(|| "알 수 없음".into());
    ui.set_dl_info(
        format!(
            "{} ({}) 를 Hugging Face(unsloth/gemma-4-E2B-it-GGUF)에서 받아 {} 에 둔다. 남은 공간 {free}. 모델 라이선스 {}: 받으면 Gemma 4 이용 약관에 동의하는 것으로 본다.",
            M.title,
            gb(M.size),
            dir.display(),
            M.license
        )
        .into(),
    );
    ui.set_dl_state(1);
}

fn dl_start(ui: &AppWindow, p: Poster) {
    use n2md_core::convert::embedded::{DEFAULT_MODEL as M, Progress, download_model};
    use std::sync::atomic::Ordering;
    DL_CANCEL.store(false, Ordering::SeqCst);
    ui.set_dl_state(2);
    ui.set_dl_value(0.0);
    ui.set_dl_text("연결 중...".into());
    log(ui, &format!("모델 받기 시작: {} ({})", M.title, M.url));
    std::thread::spawn(move || {
        let mut last = -1i64;
        // 속도의 기준: 단계, 그 단계를 시작할 때 이미 있던 몫(이어받기), 시작 시각
        let mut base = ("", 0, std::time::Instant::now());
        let r = download_model(&M, |pr| {
            let (stage, done, total) = match pr {
                Progress::Download { done, total } => ("받는 중", done, total),
                Progress::Verify { done, total } => ("sha256 확인 중", done, total),
            };
            if base.0 != stage {
                base = (stage, done, std::time::Instant::now());
            }
            let pct = (done * 1000 / total.max(1)) as i64;
            if pct != last {
                last = pct;
                let speed = done.saturating_sub(base.1) as f64
                    / base.2.elapsed().as_secs_f64().max(0.1)
                    / 1e6;
                p.send(Msg::Dl(
                    done as f32 / total as f32,
                    format!(
                        "{stage} {:.1}% ({} / {}, {speed:.0}MB/s)",
                        pct as f32 / 10.0,
                        gb(done),
                        gb(total)
                    ),
                ));
            }
            !DL_CANCEL.load(Ordering::SeqCst)
        });
        p.send(Msg::DlDone(r.map(|p| p.to_string_lossy().into_owned())));
    });
}

/// 변환 결과 파일이나 저장 폴더를 연다. 그 사이 옮겼거나 지웠으면 상태 줄에 알린다.
fn open_result(ui: &AppWindow, p: &Poster, path: &Path) {
    debug(&format!("open {}", path.display()));
    if path.exists() {
        open_default(&path.to_string_lossy(), p);
    } else {
        let msg = format!("열 수 없음, 옮겼거나 지운 듯함: {}", path.display());
        log(ui, &msg);
        set_status(ui, &msg, ST_WARN);
    }
}

/// 파일·폴더·URL 을 시스템 기본 앱으로 연다. 실패하면 상태 줄에 알린다.
/// `cmd /C start` 는 파일 이름의 `&`·`%` 를 명령으로 읽으므로 쓰지 않는다.
#[cfg(windows)]
fn open_default(target: &str, p: &Poster) {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide: Vec<u16> = target.encode_utf16().chain([0]).collect();
    // SAFETY: wide 는 0 으로 끝나고 호출이 끝날 때까지 살아 있다. 나머지 포인터는 비워도 된다.
    let code = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            wide.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    // 32 이하면 실패, 31 은 연결된 앱 없음
    if code <= 32 {
        open_failed(p, target, &format!("오류 {code}"));
    }
}

#[cfg(not(windows))]
fn open_default(target: &str, p: &Poster) {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let (target, p) = (target.to_string(), p.clone());
    // xdg-open 은 연 앱이 끝날 때까지 돌아오지 않을 수 있어 작업 스레드에서 기다린다
    std::thread::spawn(
        move || match std::process::Command::new(opener).arg(&target).status() {
            Ok(s) if s.success() => {}
            Ok(s) => open_failed(&p, &target, &s.to_string()),
            Err(e) => open_failed(&p, &target, &format!("{opener}: {e}")),
        },
    );
}

fn open_failed(p: &Poster, target: &str, why: &str) {
    p.send(Msg::Log(format!("열기 실패: {target} ({why})")));
    p.send(Msg::Status(
        "열지 못함. 기본 앱이 정해져 있는지 확인할 것".into(),
        ST_WARN,
    ));
}

fn run_single(ui: &AppWindow, p: Poster, scope: &Scope, polish: bool) {
    if ui.get_converting() {
        return;
    }
    let s = st();
    let pending = targets(&s.single, scope);
    if pending.is_empty() {
        let msg = if s.single.row_count() > 0 {
            "다시 변환할 파일이 목록에 없음"
        } else {
            "변환할 파일을 추가해주세요."
        };
        set_status(ui, msg, ST_WARN);
        return;
    }
    reset_rows(&s.single, &pending);
    refresh_counts(ui);
    let output = ui.get_single_output().to_string();
    let opts = llm_options(ui, polish);
    ui.set_converting(true);
    ui.set_progress(0.0);
    std::thread::spawn(move || {
        let total = pending.len();
        p.send(Msg::Status("변환 중...".into(), ST_BUSY));
        p.send(Msg::Log(format!(
            "\n{RULE}\n파일 변환 시작 (총 {total}개)\n{RULE}"
        )));
        let (mut ok, mut warned) = (0, 0);
        for (i, path) in pending.iter().enumerate() {
            let input = PathBuf::from(path);
            let name = input
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !input.exists() {
                p.send(Msg::FileError(path.clone(), "파일 없음".into()));
                p.send(Msg::Log(format!("  [건너뜀] 파일 없음: {name}")));
            } else {
                let out_dir = if output.is_empty() {
                    input.parent().map(Path::to_path_buf).unwrap_or_default()
                } else {
                    PathBuf::from(&output)
                };
                p.send(Msg::Log(format!("  변환 중: {name}")));
                match convert_file(&input, &out_dir, None, false, &opts) {
                    Ok(out) => {
                        ok += 1;
                        p.send(Msg::Log(format!("  저장: {}", file_name(&out))));
                        warned += drain_warnings(&opts, &p, "    ");
                        p.send(Msg::FileDone(path.clone(), out));
                    }
                    Err(e) => {
                        p.send(Msg::Log(format!("  실패: {name}: {e}")));
                        p.send(Msg::FileError(path.clone(), e.to_string()));
                    }
                }
            }
            p.send(Msg::Progress((i + 1) as f32 / total as f32));
        }
        p.send(Msg::Log(format!("\n완료! (성공: {ok}/{total})")));
        p.send(done_status("변환 완료", ok, total, warned));
        p.send(Msg::Converting(false));
    });
}

fn run_folder(ui: &AppWindow, p: Poster, scope: &Scope, polish: bool) {
    if ui.get_converting() {
        return;
    }
    let s = st();
    let pending = targets(&s.folder, scope);
    if pending.is_empty() {
        let msg = if s.folder.row_count() > 0 {
            "다시 변환할 폴더가 목록에 없음"
        } else {
            "변환할 폴더를 추가해주세요."
        };
        set_status(ui, msg, ST_WARN);
        return;
    }
    let exts = selected_exts();
    if exts.is_empty() {
        set_status(ui, "변환할 확장자를 하나 이상 선택해주세요.", ST_WARN);
        return;
    }
    reset_rows(&s.folder, &pending);
    rescan_folders(ui);
    let output = ui.get_folder_output().to_string();
    let recursive = ui.get_include_subfolders();
    let opts = llm_options(ui, polish);
    ui.set_converting(true);
    ui.set_progress(0.0);
    std::thread::spawn(move || {
        p.send(Msg::Status("일괄 변환 중...".into(), ST_BUSY));
        p.send(Msg::Log(format!(
            "\n{RULE}\n폴더 일괄 변환 시작 (총 {}개 폴더)\n{RULE}",
            pending.len()
        )));
        let (mut all_ok, mut all_total, mut warned) = (0usize, 0usize, 0usize);
        for folder in &pending {
            let dir = PathBuf::from(folder);
            if !dir.is_dir() {
                p.send(Msg::FolderDone(folder.clone(), 0, 0, PathBuf::new()));
                continue;
            }
            p.send(Msg::Log(format!(
                "\n[폴더] {}",
                truncate_path(folder, MAX_PATH_DISPLAY)
            )));
            let out_dir = if output.is_empty() {
                dir.clone()
            } else {
                PathBuf::from(&output)
            };
            let files = collect_files(&dir, &exts, recursive);
            if files.is_empty() {
                p.send(Msg::FolderDone(folder.clone(), 0, 0, PathBuf::new()));
                p.send(Msg::Log("  파일 없음".into()));
                continue;
            }
            all_total += files.len();
            p.send(Msg::Log(format!("  {}개 파일 발견", files.len())));
            let mut ok = 0;
            for (i, f) in files.iter().enumerate() {
                let name = f
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                p.send(Msg::Log(format!("  변환 중: {name}")));
                match convert_file(f, &out_dir, Some(&dir), recursive, &opts) {
                    Ok(out) => {
                        ok += 1;
                        p.send(Msg::Log(format!("    저장: {}", file_name(&out))));
                        warned += drain_warnings(&opts, &p, "      ");
                    }
                    Err(e) => p.send(Msg::Log(format!("    실패: {name}: {e}"))),
                }
                p.send(Msg::Progress((i + 1) as f32 / files.len() as f32));
            }
            all_ok += ok;
            p.send(Msg::FolderDone(folder.clone(), ok, files.len(), out_dir));
        }
        p.send(Msg::Log(format!(
            "\n전체 완료! (총 성공: {all_ok}/{all_total})"
        )));
        p.send(done_status("일괄 변환 완료", all_ok, all_total, warned));
        p.send(Msg::Converting(false));
    });
}

// ── main ────────────────────────────────────────────────────

fn main() -> Result<(), slint::PlatformError> {
    let dnd_ok = choose_backend();
    let ui = AppWindow::new()?;
    #[cfg(target_os = "linux")]
    prefer_korean_font();
    load_settings(&ui);

    let state = State {
        single: Rc::new(VecModel::default()),
        folder: Rc::new(VecModel::default()),
        exts: Rc::new(VecModel::from(
            SUPPORTED_EXTENSIONS
                .iter()
                .map(|e| ExtItem {
                    name: (*e).into(),
                    checked: true,
                })
                .collect::<Vec<_>>(),
        )),
        log: Rc::new(VecModel::default()),
        held: Rc::default(),
    };
    ui.set_single_items(ModelRc::from(state.single.clone()));
    ui.set_folder_items(ModelRc::from(state.folder.clone()));
    ui.set_exts(ModelRc::from(state.exts.clone()));
    ui.set_log_lines(ModelRc::from(state.log.clone()));
    STATE.with(|s| s.set(state).ok().expect("상태 중복 초기화"));
    refresh_ext_summary(&ui, &selected_exts());

    let theme = ui.global::<Theme>();
    theme.set_dark(detect_dark());
    theme.set_mono_font(mono_font().into());
    ui.set_version(format!("v{}", n2md_core::VERSION).into());
    if !dnd_ok {
        ui.set_dnd_ok(false);
        ui.set_dnd_text("드래그 앤 드롭 미지원 (Wayland)".into());
    }

    let poster = Poster(ui.as_weak());

    // 대화상자
    {
        let p = poster.clone();
        ui.on_add_files(move || pick_files(p.clone()));
        let p = poster.clone();
        ui.on_add_folder(move || {
            pick_folder(
                p.clone(),
                "변환할 문서들이 있는 폴더 선택",
                |d| Msg::AddFolders(vec![d]),
            )
        });
        let p = poster.clone();
        ui.on_browse_single_output(move || {
            pick_folder(p.clone(), "마크다운을 저장할 폴더 선택", |d| {
                Msg::SingleOutput(d.to_string_lossy().into_owned())
            })
        });
        let p = poster.clone();
        ui.on_browse_folder_output(move || {
            pick_folder(p.clone(), "마크다운을 저장할 폴더 선택", |d| {
                Msg::FolderOutput(d.to_string_lossy().into_owned())
            })
        });
    }

    // 목록 편집
    let w = ui.as_weak();
    ui.on_remove_single(move |path| remove_row(&w.unwrap(), &st().single, &path));
    let w = ui.as_weak();
    ui.on_remove_folder(move |path| remove_row(&w.unwrap(), &st().folder, &path));
    let w = ui.as_weak();
    ui.on_clear_single(move || {
        st().single.clear();
        refresh_counts(&w.unwrap());
    });
    let w = ui.as_weak();
    ui.on_clear_folder(move || {
        st().folder.clear();
        refresh_counts(&w.unwrap());
    });

    // 확장자 선택
    let set_exts = |w: Weak<AppWindow>, f: fn(usize, bool) -> bool| {
        move || {
            let exts = st().exts;
            for i in 0..exts.row_count() {
                let mut e = exts.row_data(i).unwrap();
                e.checked = f(i, e.checked);
                exts.set_row_data(i, e);
            }
            rescan_folders(&w.unwrap());
        }
    };
    ui.on_select_all_exts(set_exts(ui.as_weak(), |_, _| true));
    ui.on_deselect_all_exts(set_exts(ui.as_weak(), |_, _| false));
    ui.on_invert_exts(set_exts(ui.as_weak(), |_, c| !c));
    let w = ui.as_weak();
    ui.on_toggle_ext(move |i| {
        let exts = st().exts;
        if let Some(mut e) = exts.row_data(i as usize) {
            e.checked = !e.checked;
            exts.set_row_data(i as usize, e);
        }
        rescan_folders(&w.unwrap());
    });
    let w = ui.as_weak();
    ui.on_subfolders_toggled(move || rescan_folders(&w.unwrap()));

    // 변환·로그
    let (w, p) = (ui.as_weak(), poster.clone());
    ui.on_start_single(move || start(&w.unwrap(), p.clone(), false, Scope::Auto));
    let (w, p) = (ui.as_weak(), poster.clone());
    ui.on_redo_all(move || {
        let ui = w.unwrap();
        start(&ui, p.clone(), ui.get_page() == 1, Scope::All);
    });
    let (w, p) = (ui.as_weak(), poster.clone());
    ui.on_redo_one(move |path| {
        let ui = w.unwrap();
        start(&ui, p.clone(), ui.get_page() == 1, Scope::One(path.into()));
    });
    let (w, p) = (ui.as_weak(), poster.clone());
    ui.on_start_raw(move || {
        let ui = w.unwrap();
        if ui.get_converting() {
            return;
        }
        ui.set_llm_notice("".into());
        // 보류한 변환과 같은 화면이면 그 대상을 그대로 변환한다
        let folder = ui.get_page() == 1;
        let held = st().held.borrow_mut().take();
        let scope = held.filter(|h| h.0 == folder).map_or(Scope::Auto, |h| h.1);
        run(&ui, p.clone(), folder, &scope, false);
    });
    let (w, p) = (ui.as_weak(), poster.clone());
    ui.on_start_folder(move || start(&w.unwrap(), p.clone(), true, Scope::Auto));
    let w = ui.as_weak();
    ui.on_key_delete(move || {
        let ui = w.unwrap();
        delete_key(&ui, Poster(ui.as_weak()));
    });
    // 변환하지 않고 닫아도 고른 엔진과 모델을 남긴다
    let w = ui.as_weak();
    ui.window().on_close_requested(move || {
        save_settings(&w.unwrap());
        slint::CloseRequestResponse::HideWindow
    });
    let w = ui.as_weak();
    ui.on_key_save(move || {
        let ui = w.unwrap();
        save_key(&ui, Poster(ui.as_weak()));
    });
    // OpenRouter 를 고른 때만 보안 저장소를 연다
    let w = ui.as_weak();
    ui.on_key_check(move || {
        let ui = w.unwrap();
        key_task(&ui, Poster(ui.as_weak()), || None);
    });
    if ui.get_llm_enabled() && ui.get_llm_backend() == 3 {
        ui.invoke_key_check();
    }
    let w = ui.as_weak();
    ui.on_dl_ask(move || dl_ask(&w.unwrap()));
    let (w, p) = (ui.as_weak(), poster.clone());
    ui.on_dl_start(move || dl_start(&w.unwrap(), p.clone()));
    let w = ui.as_weak();
    ui.on_dl_cancel(move || {
        let ui = w.unwrap();
        if ui.get_dl_state() == 2 {
            DL_CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
        } else {
            ui.set_dl_state(0);
        }
    });
    let p = poster.clone();
    ui.on_open_license(move || {
        open_default(n2md_core::convert::embedded::DEFAULT_MODEL.license_url, &p)
    });
    let (w, p) = (ui.as_weak(), poster.clone());
    ui.on_open_result(move |path| open_result(&w.unwrap(), &p, Path::new(path.as_str())));
    let (w, p) = (ui.as_weak(), poster.clone());
    ui.on_open_result_folder(move |path| {
        if let Some(dir) = Path::new(path.as_str()).parent() {
            open_result(&w.unwrap(), &p, dir);
        }
    });
    let w = ui.as_weak();
    ui.on_clear_log(move || {
        let ui = w.unwrap();
        st().log.clear();
        ui.set_progress(0.0);
        set_status(&ui, "준비됨", ST_PLAIN);
    });

    // 파일 드롭 (winit 이벤트를 직접 받는다)
    let w = ui.as_weak();
    ui.window().on_winit_window_event(move |_win, ev| {
        let Some(ui) = w.upgrade() else {
            return EventResult::Propagate;
        };
        match ev {
            WindowEvent::HoveredFile(path) => {
                debug(&format!("hovered {}", path.display()));
                ui.set_drop_hover(true);
            }
            WindowEvent::HoveredFileCancelled => ui.set_drop_hover(false),
            WindowEvent::DroppedFile(path) => {
                debug(&format!("dropped {}", path.display()));
                ui.set_drop_hover(false);
                if ui.get_page() == 0 {
                    add_single(&ui, vec![path.clone()]);
                } else {
                    add_folders(&ui, vec![path.clone()]);
                }
            }
            _ => {}
        }
        EventResult::Propagate
    });

    // 명령행 인자: 파일은 단일 목록, 폴더는 폴더 목록
    let args: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        // 끌어 놓은 경로와 같은 꼴이어야 같은 파일이 두 줄로 들어가지 않는다
        .map(|a| std::path::absolute(&a).unwrap_or_else(|_| a.into()))
        .collect();
    let (dirs, files): (Vec<_>, Vec<_>) = args.into_iter().partition(|p| p.is_dir());
    if !files.is_empty() {
        add_single(&ui, files);
    }
    if !dirs.is_empty() {
        add_folders(&ui, dirs);
        ui.set_page(1);
    }
    if std::env::var_os("N2MD_SUBFOLDERS").is_some() {
        ui.set_include_subfolders(true);
        rescan_folders(&ui);
    }
    if std::env::var("N2MD_PAGE").as_deref() == Ok("2") {
        ui.set_page(2);
    } else if std::env::var("N2MD_PAGE").as_deref() == Ok("1") {
        ui.set_page(1);
    }
    if std::env::var_os("N2MD_LOG").is_some() {
        ui.set_log_open(true);
    }
    if std::env::var_os("N2MD_EXTS").is_some() {
        ui.invoke_open_exts();
    }
    refresh_counts(&ui);

    log(
        &ui,
        &format!("n2md v{} (Rust, Slint 1.19.1)", n2md_core::VERSION),
    );
    if !dnd_ok {
        log(
            &ui,
            "Wayland 세션: 파일 드롭을 받지 못함 (N2MD_WAYLAND 해제 시 X11 로 실행)",
        );
    }
    {
        let p = poster.clone();
        std::thread::spawn(move || {
            p.send(Msg::Log(
                "변환 엔진: Rust (Python 없이 모든 형식 변환)".into(),
            ));
            use n2md_core::convert::ocr;
            match ocr::languages() {
                None => p.send(Msg::Log(
                    "OCR: tesseract 를 찾지 못함 - 이미지·스캔 PDF 는 설치 안내만 저장됨".into(),
                )),
                Some(_) if ocr::korean_missing() => p.send(Msg::Log(
                    "OCR: 한국어 언어팩(kor)이 없음 - 한글을 제대로 읽지 못함, 언어팩을 설치할 것"
                        .into(),
                )),
                Some(l) => p.send(Msg::Log(format!("OCR: tesseract 언어 {l}"))),
            }
            if n2md_core::convert::python_fallback_enabled() {
                match python::bridge().setup() {
                    Ok(s) => p.send(Msg::Log(format!(
                        "Python 대체 경로: {}",
                        s.python.display()
                    ))),
                    Err(e) => p.send(Msg::Log(format!("Python 대체 경로 사용 불가: {e}"))),
                }
            }
        });
    }

    // 자동 변환 (검증용)
    let auto = std::env::var("N2MD_AUTOSTART").unwrap_or_default();
    let auto_timer = slint::Timer::default();
    if !auto.is_empty() {
        let (w, p) = (ui.as_weak(), poster.clone());
        auto_timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(800),
            move || {
                let ui = w.unwrap();
                if auto == "folder" {
                    start(&ui, p.clone(), true, Scope::Auto);
                } else if auto == "model-ask" {
                    dl_ask(&ui);
                } else if auto == "model-get" {
                    dl_start(&ui, p.clone());
                } else {
                    start(&ui, p.clone(), false, Scope::Auto);
                }
            },
        );
    }

    let r = ui.run();
    save_settings(&ui);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(rows: &[(&str, i32)]) -> VecModel<Item> {
        let rows = rows.iter().map(|(p, status)| Item {
            status: *status,
            badge: "이전 결과".into(),
            out: "이전.md".into(),
            ..make_item(Path::new(p))
        });
        VecModel::from(rows.collect::<Vec<_>>())
    }

    #[test]
    fn auto_takes_pending_first() {
        let m = list(&[("a", ROW_DONE), ("b", ROW_PENDING), ("c", ROW_ERROR)]);
        assert_eq!(targets(&m, &Scope::Auto), ["b"]);
        assert_eq!(targets(&m, &Scope::All), ["a", "b", "c"]);
        assert_eq!(targets(&m, &Scope::One("a".into())), ["a"]);
        assert!(targets(&m, &Scope::One("없음".into())).is_empty());
    }

    #[test]
    fn auto_redoes_all_when_nothing_pending() {
        let m = list(&[("a", ROW_DONE), ("b", ROW_PARTIAL), ("c", ROW_ERROR)]);
        assert_eq!(targets(&m, &Scope::Auto), ["a", "b", "c"]);
        assert!(targets(&list(&[]), &Scope::Auto).is_empty());
    }

    #[test]
    fn reset_touches_only_given_rows() {
        let m = list(&[("a", ROW_DONE), ("b", ROW_ERROR)]);
        reset_rows(&m, &["b".into()]);
        assert_eq!(m.row_data(0).unwrap().status, ROW_DONE);
        let b = m.row_data(1).unwrap();
        assert_eq!((b.status, b.badge.as_str()), (ROW_PENDING, ""));
        assert_eq!(
            (b.out.as_str(), m.row_data(0).unwrap().out.as_str()),
            ("", "이전.md")
        );
    }
}
