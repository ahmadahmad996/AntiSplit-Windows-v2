//! Embeds the icon, version info and Windows manifest into AntiSplit.exe.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if env == "msvc" {
        // Visual Studio toolchain: rc.exe produces a .res the MSVC linker accepts.
        let res = out.join("app.res");
        let ok = Command::new("rc").args(["/nologo", "/fo"]).arg(&res).arg("assets/app.rc").status().map(|s| s.success()).unwrap_or(false);
        if ok {
            println!("cargo:rustc-link-arg-bins={}", res.display());
        } else {
            println!("cargo:warning=rc.exe not found - building without icon");
        }
        return;
    }
    // MinGW toolchain (also used for cross compiling from Linux)
    let obj = out.join("app_res.o");
    let windres = ["x86_64-w64-mingw32-windres", "windres"]
        .into_iter()
        .find(|w| Command::new(w).arg("--version").output().is_ok());
    match windres {
        Some(w) => {
            let ok = Command::new(w)
                .current_dir("assets")
                .args(["app.rc", "-O", "coff", "-o"])
                .arg(&obj)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                println!("cargo:rustc-link-arg-bins={}", obj.display());
            }
        }
        None => println!("cargo:warning=windres not found - building without icon"),
    }
}
