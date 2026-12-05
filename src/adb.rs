//! Android Debug Bridge helpers: find adb.exe, list devices, read device specs, install.
use anyhow::{bail, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const PLATFORM_TOOLS_URL: &str = "https://dl.google.com/android/repository/platform-tools-latest-windows.zip";

fn cmd(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

pub fn app_dir() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| ".".into())
}

pub fn find_adb() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "adb.exe" } else { "adb" };
    let dir = app_dir();
    for c in [dir.join("platform-tools").join(exe), dir.join(exe)] {
        if c.is_file() {
            return Some(c);
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let p = PathBuf::from(local).join("Android").join("Sdk").join("platform-tools").join(exe);
        if p.is_file() {
            return Some(p);
        }
    }
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|p| p.join(exe)).find(|p| p.is_file()))
}

fn run(adb: &Path, args: &[&str]) -> Result<String> {
    let o = cmd(adb).args(args).output()?;
    let mut s = String::from_utf8_lossy(&o.stdout).to_string();
    s.push_str(&String::from_utf8_lossy(&o.stderr));
    if !o.status.success() {
        bail!("{}", s.trim());
    }
    Ok(s)
}

#[derive(Clone, Debug)]
pub struct Device {
    pub serial: String,
    pub state: String,
    pub model: String,
}

pub fn devices(adb: &Path) -> Result<Vec<Device>> {
    let out = run(adb, &["devices", "-l"])?;
    Ok(out
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty() && !l.starts_with('*'))
        .map(|l| {
            let mut parts = l.split_whitespace();
            let serial = parts.next().unwrap_or("").to_string();
            let state = parts.next().unwrap_or("").to_string();
            let model = l.split_whitespace().find_map(|p| p.strip_prefix("model:")).unwrap_or("").replace('_', " ");
            Device { serial, state, model }
        })
        .collect())
}

pub struct Specs {
    pub abi: String,
    pub density: String,
    pub language: String,
    pub sdk: String,
}

fn density_bucket(dpi: u32) -> &'static str {
    match dpi {
        0..=140 => "ldpi",
        141..=200 => "mdpi",
        201..=220 => "tvdpi",
        221..=280 => "hdpi",
        281..=400 => "xhdpi",
        401..=560 => "xxhdpi",
        _ => "xxxhdpi",
    }
}

pub fn specs(adb: &Path, serial: &str) -> Result<Specs> {
    let prop = |p: &str| run(adb, &["-s", serial, "shell", "getprop", p]).map(|s| s.trim().to_string()).unwrap_or_default();
    let abi = prop("ro.product.cpu.abi").replace('-', "_");
    let mut locale = prop("persist.sys.locale");
    if locale.is_empty() {
        locale = prop("ro.product.locale");
    }
    let language = locale.split(['-', '_']).next().unwrap_or("en").to_string();
    let wm = run(adb, &["-s", serial, "shell", "wm", "density"]).unwrap_or_default();
    let dpi = wm
        .lines()
        .filter_map(|l| l.rsplit(':').next().and_then(|v| v.trim().parse::<u32>().ok()))
        .last()
        .unwrap_or_else(|| prop("ro.sf.lcd_density").parse().unwrap_or(420));
    Ok(Specs { abi, density: density_bucket(dpi).into(), language, sdk: prop("ro.build.version.sdk") })
}

pub fn install(adb: &Path, serial: &str, apks: &[PathBuf]) -> Result<String> {
    let mut args: Vec<String> = vec!["-s".into(), serial.into()];
    args.push(if apks.len() > 1 { "install-multiple".into() } else { "install".into() });
    args.push("-r".into());
    args.push("-d".into());
    for a in apks {
        args.push(a.to_string_lossy().into());
    }
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run(adb, &refs)
}

/// Downloads Google's platform-tools next to the program using Windows PowerShell.
pub fn download_platform_tools() -> Result<PathBuf> {
    let dir = app_dir();
    let zip = dir.join("platform-tools.zip");
    let script = format!(
        "$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -Uri '{}' -OutFile '{}'; Expand-Archive -Force -Path '{}' -DestinationPath '{}'; Remove-Item '{}'",
        PLATFORM_TOOLS_URL,
        zip.display(),
        zip.display(),
        dir.display(),
        zip.display()
    );
    run(Path::new("powershell"), &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])?;
    find_adb().ok_or_else(|| anyhow::anyhow!("adb.exe not found after download"))
}
