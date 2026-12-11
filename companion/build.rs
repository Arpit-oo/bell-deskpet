// Embeds the Bell logo + version info into bell.exe so Windows (taskbar, Explorer, Task
// Manager, notifications) shows "Bell" with its own icon instead of the default exe icon.
fn main() {
    println!("cargo:rerun-if-changed=assets/bell.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/bell.ico"); // resource id 1
        res.set("FileDescription", "Bell");
        res.set("ProductName", "Bell");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon not embedded: {e}");
        }
    }
}
