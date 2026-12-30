use std::path::PathBuf;

fn main() {
    tauri_build::build();
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_DIR");
    if let Some(target_dir) = std::env::var_os("CARGO_TARGET_DIR") {
        let path = PathBuf::from(target_dir);
        let path = if path.is_absolute() {
            path
        } else {
            PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory"))
                .join(path)
        };
        println!("cargo:rustc-env=TASSELBOT_TARGET_DIR={}", path.display());
    }
}
