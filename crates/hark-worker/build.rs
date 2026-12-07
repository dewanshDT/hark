fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../app/windows/runner/resources/app_icon.ico")
        .set("ProductName", "Hark")
        .set("FileDescription", "Hark speech worker")
        .set("CompanyName", "Dewansh Singh Thakur")
        .set("LegalCopyright", "Copyright (c) 2026 Dewansh Singh Thakur")
        .set("InternalName", "hark-worker")
        .set("OriginalFilename", "hark-worker.exe");
    res.compile()
        .expect("embed the Windows icon and version info");
    println!("cargo:rerun-if-changed=../../app/windows/runner/resources/app_icon.ico");
}
