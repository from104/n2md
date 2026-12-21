fn main() {
    slint_build::compile("ui/app.slint").expect("Slint 컴파일 실패");

    // Windows 실행 파일에 앱 아이콘과 버전 정보를 넣는다. 빌드 스크립트는 호스트에서 돌므로
    // cfg!(windows) 가 아니라 대상 OS 환경변수로 가른다.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=../packaging/n2md.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../packaging/n2md.ico")
            .set("ProductName", "n2md")
            .set("FileDescription", "n2md - Nothing to Markdown");
        res.compile().expect("Windows 리소스 컴파일 실패");
    }
}
