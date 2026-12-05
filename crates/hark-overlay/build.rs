fn main() {
    // macOS draws with Core Animation; only the other platforms compile the Slint component.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        slint_build::compile("ui/overlay.slint").unwrap();
    }
}
