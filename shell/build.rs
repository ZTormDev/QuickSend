fn main() {
    #[cfg(windows)]
    {
        let icon = "../desktop/src-tauri/icons/icon.ico";
        println!("cargo:rerun-if-changed={icon}");
        if std::path::Path::new(icon).exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon(icon);
            res.set("FileDescription", "QuickSend - Send to Phone");
            res.set("ProductName", "QuickSend");
            res.compile().expect("compiling Windows resources");
        }
    }
}
