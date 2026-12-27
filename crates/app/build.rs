fn main() {
    println!("cargo:rerun-if-env-changed=GITHUB_RUN_NUMBER");
    let build = std::env::var("GITHUB_RUN_NUMBER").unwrap_or_else(|_| {
        // Bản cục bộ dùng số commit trên nhánh hiện tại.
        if std::path::Path::new("../../.git").is_dir() {
            println!("cargo:rerun-if-changed=../../.git/HEAD");
            println!("cargo:rerun-if-changed=../../.git/refs/heads");
        }
        std::process::Command::new("git")
            .args(["rev-list", "--count", "HEAD"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_else(|| "0".into())
    });
    println!("cargo:rustc-env=GRIDCALM_BUILD={build}");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Err(err) = res.compile() {
            println!("cargo:warning=failed to embed Windows icon: {err}");
        }
    }
}
