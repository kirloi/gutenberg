//! On Windows the icon and the name of an app are inside it.
fn main() {
    println!("cargo::rerun-if-changed=../../packaging/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("../../packaging/icon.ico").set("ProductName", "Gutenberg").set("FileDescription", "Gutenberg").set("LegalCopyright", "GPL-3.0");
    r.compile().expect("the Windows SDK is part of Rust's build tools");
}
