//! 기존 Python 변환기(`main.py`)를 하위 프로세스로 호출하는 임시 변환기.
//!
//! 설정 (환경변수):
//! - `N2MD_PYTHON`: Python 실행 파일. 없으면 저장소의 `venv`/`.venv`, 그다음 `python3`/`python` 순으로
//!   `import typer, converters` 가 되는 것을 고른다.
//! - `N2MD_PY_ROOT`: `main.py` 와 `converters/` 가 있는 폴더. 없으면 실행 파일 위치와
//!   현재 폴더에서 위로 올라가며 찾는다.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{ConvertOptions, Converter, Error, Result};

pub struct PythonBridge {
    setup: OnceLock<std::result::Result<Setup, String>>,
}

#[derive(Clone, Debug)]
pub struct Setup {
    pub python: PathBuf,
    pub root: PathBuf,
}

static BRIDGE: PythonBridge = PythonBridge {
    setup: OnceLock::new(),
};
static SEQ: AtomicU64 = AtomicU64::new(0);

pub fn bridge() -> &'static PythonBridge {
    &BRIDGE
}

fn command(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: 콘솔 창 깜박임 방지
    }
    cmd
}

fn find_root() -> Option<PathBuf> {
    if let Some(r) = std::env::var_os("N2MD_PY_ROOT") {
        return Some(PathBuf::from(r));
    }
    let is_root = |d: &Path| d.join("main.py").is_file() && d.join("converters").is_dir();
    let starts = [
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf)),
        std::env::current_dir().ok(),
    ];
    starts
        .into_iter()
        .flatten()
        .find_map(|s| s.ancestors().find(|d| is_root(d)).map(Path::to_path_buf))
}

fn candidates(root: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(p) = std::env::var_os("N2MD_PYTHON") {
        v.push(PathBuf::from(p));
        return v;
    }
    for venv in ["venv", ".venv"] {
        if cfg!(windows) {
            v.push(root.join(venv).join("Scripts").join("python.exe"));
        } else {
            v.push(root.join(venv).join("bin").join("python"));
        }
    }
    v.push(PathBuf::from(if cfg!(windows) {
        "python"
    } else {
        "python3"
    }));
    v.push(PathBuf::from("python"));
    v
}

fn usable(python: &Path, root: &Path) -> bool {
    command(python)
        .args(["-c", "import typer, converters"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

impl PythonBridge {
    /// Python 실행 파일과 저장소 위치를 찾는다 (처음 한 번만 검사).
    pub fn setup(&self) -> std::result::Result<Setup, String> {
        self.setup
            .get_or_init(|| {
                let root = find_root()
                    .ok_or("main.py 위치를 찾지 못함 (N2MD_PY_ROOT 로 지정)".to_string())?;
                let tried = candidates(&root);
                tried
                    .iter()
                    .find(|p| usable(p, &root))
                    .map(|p| Setup {
                        python: p.clone(),
                        root: root.clone(),
                    })
                    .ok_or_else(|| {
                        let names: Vec<_> = tried.iter().map(|p| p.display().to_string()).collect();
                        format!(
                            "변환용 Python 을 찾지 못함 (시도: {}). N2MD_PYTHON 으로 지정",
                            names.join(", ")
                        )
                    })
            })
            .clone()
    }
}

/// rich 가 찍은 오류 출력에서 사람이 읽을 한 줄을 뽑는다.
fn error_line(stdout: &str, stderr: &str) -> String {
    let pick = |s: &str| {
        s.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .find(|l| l.contains("Error") || l.contains("Failed") || l.contains("오류"))
            .map(str::to_string)
    };
    pick(stdout)
        .or_else(|| pick(stderr))
        .or_else(|| {
            stderr
                .lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "알 수 없는 오류".into())
}

impl Converter for PythonBridge {
    fn name(&self) -> &str {
        "python"
    }

    fn convert(&self, input: &str, opts: &ConvertOptions) -> Result<String> {
        let setup = self.setup().map_err(Error)?;
        let tmp = std::env::temp_dir().join(format!(
            "n2md-{}-{}.md",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let mut cmd = command(&setup.python);
        cmd.arg("-X")
            .arg("utf8")
            .arg("main.py")
            .arg(input)
            .arg("--output")
            .arg(&tmp);
        if let Some(m) = &opts.model {
            cmd.arg("--model").arg(m);
        }
        let out = cmd
            .current_dir(&setup.root)
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("COLUMNS", "200")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| Error(format!("Python 실행 실패: {e}")))?;
        let result = if out.status.success() {
            std::fs::read_to_string(&tmp).map_err(|e| Error(format!("결과 읽기 실패: {e}")))
        } else {
            let msg = error_line(
                &String::from_utf8_lossy(&out.stdout),
                &String::from_utf8_lossy(&out.stderr),
            );
            Err(Error(msg))
        };
        let _ = std::fs::remove_file(&tmp);
        result
    }
}
