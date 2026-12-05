#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! AntiSplit for Windows - merge split APKs (APKS / XAPK / APKM) into a single APK.

mod adb;
mod apktools;
mod axmltext;
mod i18n;
mod rtl;
mod arsc;
mod axml;
mod bin;
mod cli;
mod gui;
mod merge;
mod sign;
mod strpool;
mod zipw;

/// Windows 10 (build 10240) or newer is required.
#[cfg(windows)]
fn windows_too_old() -> bool {
    #[repr(C)]
    struct OsVersionInfo {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        csd: [u16; 128],
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
    }
    let mut v = OsVersionInfo { size: std::mem::size_of::<OsVersionInfo>() as u32, major: 0, minor: 0, build: 0, platform: 0, csd: [0; 128] };
    unsafe { RtlGetVersion(&mut v) };
    v.major < 10
}

#[cfg(windows)]
fn show_too_old() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let text = w("AntiSplit requires Windows 10 or newer.\nWindows 7, 8 and 8.1 are not supported.\n\nيتطلب AntiSplit نظام Windows 10 أو أحدث.\nلا يعمل على Windows 7 و 8 و 8.1.");
    let title = w("AntiSplit");
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
}

fn main() {
    #[cfg(windows)]
    if windows_too_old() {
        show_too_old();
        std::process::exit(1);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if cli::is_cli(&args) {
        cli::attach_console();
        std::process::exit(cli::run(&args));
    }
    if let Err(e) = gui::run(args.into_iter().map(std::path::PathBuf::from).filter(|p| p.exists()).collect()) {
        eprintln!("{e}");
    }
}
