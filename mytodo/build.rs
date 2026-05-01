fn main() {
    #[cfg(windows)]
    {
        use std::path::Path;
        if Path::new("assets/icons/icon.ico").exists() {
            let mut res = winres::WindowsResource::new();
            res.set_icon("assets/icons/icon.ico");
            if let Err(e) = res.compile() {
                println!("cargo:warning=winres compile failed: {e}");
            }
        } else {
            println!(
                "cargo:warning=assets/icons/icon.ico not found; skipping Windows icon embed"
            );
        }
    }
}
