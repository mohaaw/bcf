// Embed ICON + version info into bcf.exe for Windows targets.
//
// On Linux/macOS hosts and non-Windows targets this is a no-op. When
// cross-compiling to a Windows target, the resource compiler (rc.exe on
// MSVC hosts, windres from MinGW on other hosts) is driven via the
// `winresource` crate, which is a build-host dependency.
//
// Failures only warn: a missing resource compiler must never break a release.
use std::env;

fn main() {
    println!("cargo:rerun-if-changed=assets/bcf.ico");
    println!("cargo:rerun-if-changed=build.rs");

    let target = env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".to_string());
    let version4 = if version.split('.').count() >= 4 {
        version.clone()
    } else {
        format!("{version}.0")
    };

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/bcf.ico");
    res.set("CompanyName", "BCF contributors");
    res.set("FileDescription", "BCF - BIOS Creator and Fixer");
    res.set("FileVersion", &version4);
    res.set("InternalName", "bcf");
    res.set(
        "LegalCopyright",
        "Copyright (c) 2026 BCF contributors. MIT licensed.",
    );
    res.set("OriginalFilename", "bcf.exe");
    res.set("ProductName", "BCF - BIOS Creator and Fixer");
    res.set("ProductVersion", &version4);

    if let Err(e) = res.compile() {
        println!("cargo:warning=winresource compile failed (exe will have no icon): {e}");
    }
}
