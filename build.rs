fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let mut res = winres::WindowsResource::new();
        res.set_manifest_file("app.manifest");
        res.set_icon("assets/icon_unlocked.ico");
        res.set("FileDescription", "BabyLock Keyboard & Mouse Lock Utility");
        res.set("ProductName", "BabyLock");
        let _ = res.compile();
    }
}
