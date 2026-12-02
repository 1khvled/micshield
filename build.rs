fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Mic Shield");
        res.set("FileDescription", "Mic Shield - Equalizer APO control surface");
        res.set("OriginalFilename", "MicShield.exe");
        res.set("LegalCopyright", "GPL-3.0-or-later");
        res.set("ProductVersion", "1.0.0");
        res.set("FileVersion", "1.0.0");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icon resource failed: {e}");
        }
    }
}
