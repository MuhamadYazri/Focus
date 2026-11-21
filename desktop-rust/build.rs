fn main() {
    #[cfg(target_os = "linux")]
    {
        use std::path::Path;
        let out_dir = std::env::var_os("OUT_DIR").expect("OUT_DIR not set");
        let dirs = [
            "/usr/lib/x86_64-linux-gnu",
            "/usr/lib/aarch64-linux-gnu",
            "/usr/lib64",
            "/usr/lib",
        ];
        let has_unversioned = dirs
            .iter()
            .any(|d| Path::new(d).join("libxkbcommon-x11.so").exists());
        if !has_unversioned {
            if let Some(src) = dirs
                .iter()
                .map(|d| Path::new(d).join("libxkbcommon-x11.so.0"))
                .find(|p| p.exists())
            {
                let dst = Path::new(&out_dir).join("libxkbcommon-x11.so");
                let _ = std::fs::remove_file(&dst);
                if std::os::unix::fs::symlink(&src, &dst).is_ok() {
                    println!(
                        "cargo:rustc-link-search=native={}",
                        Path::new(&out_dir).display()
                    );
                }
            }
        }
    }
}
