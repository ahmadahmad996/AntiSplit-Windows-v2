//! Command line interface (for scripts and batch processing).
use crate::merge::{self, DeviceProfile, MergeOptions};
use crate::sign::{self, Key};
use std::path::PathBuf;

const HELP: &str = "AntiSplit for Windows - command line

  AntiSplit.exe merge <file.apks|.xapk|.apkm|folder|a.apk b.apk ...> [options]
      -o <out.apk>        output file (default: next to the input)
      --no-sign           do not sign the merged APK
      --device <abi,dpi,lang1+lang2>   keep only splits for this device
                          e.g. --device arm64_v8a,xxhdpi,en+ar
      --exclude <name>    leave out a split (can repeat)
      --key <k.pk8> --cert <c.x509.pem>   sign with your own key
      --level <0-9>       compression level for new data (default 6)
  AntiSplit.exe sign <in.apk> [-o out.apk] [--key k.pk8 --cert c.pem]
  AntiSplit.exe info <file.apk|.apks|.xapk|.apkm>
  AntiSplit.exe batch <folder> [--no-sign]   merge every archive in a folder
";

pub fn is_cli(args: &[String]) -> bool {
    matches!(args.first().map(|s| s.as_str()), Some("merge" | "sign" | "info" | "batch" | "-h" | "--help" | "help"))
}

pub fn attach_console() {
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
    }
}

fn log(s: String) {
    println!("{s}");
}

pub fn run(args: &[String]) -> i32 {
    match run_inner(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Error: {e:#}");
            1
        }
    }
}

struct Opts {
    inputs: Vec<PathBuf>,
    out: Option<PathBuf>,
    sign: bool,
    device: Option<DeviceProfile>,
    exclude: Vec<String>,
    key: Option<PathBuf>,
    cert: Option<PathBuf>,
    level: u32,
}

fn parse(args: &[String]) -> anyhow::Result<Opts> {
    let mut o = Opts { inputs: vec![], out: None, sign: true, device: None, exclude: vec![], key: None, cert: None, level: 6 };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| anyhow::anyhow!("{a} needs a value"));
        match a.as_str() {
            "-o" | "--out" => o.out = Some(val()?.into()),
            "--no-sign" => o.sign = false,
            "--exclude" => o.exclude.push(val()?),
            "--key" => o.key = Some(val()?.into()),
            "--cert" => o.cert = Some(val()?.into()),
            "--level" => o.level = val()?.parse::<u32>()?.min(9),
            "--device" => {
                let v = val()?;
                let p: Vec<&str> = v.split(',').collect();
                o.device = Some(DeviceProfile {
                    abi: p.first().unwrap_or(&"arm64_v8a").replace('-', "_"),
                    density: p.get(1).unwrap_or(&"xxhdpi").to_string(),
                    languages: p.get(2).map(|l| l.split('+').map(|s| s.to_string()).collect()).unwrap_or_default(),
                });
            }
            _ => o.inputs.push(a.into()),
        }
    }
    Ok(o)
}

fn key_of(o: &Opts) -> anyhow::Result<Key> {
    match (&o.key, &o.cert) {
        (Some(k), Some(c)) => Key::from_files(k, c),
        (None, None) => Key::builtin(),
        _ => anyhow::bail!("--key and --cert must be used together"),
    }
}

fn merge_one(inputs: &[PathBuf], o: &Opts, out: Option<PathBuf>) -> anyhow::Result<()> {
    let b = merge::load(inputs, &log)?;
    let mut sel: Vec<bool> = match &o.device {
        Some(d) => merge::select_for_device(&b.apks, d),
        None => vec![true; b.apks.len()],
    };
    for (i, a) in b.apks.iter().enumerate() {
        if o.exclude.iter().any(|e| a.name == *e || a.name.ends_with(e.as_str())) {
            sel[i] = false;
        }
    }
    let chosen: Vec<&merge::SplitApk> = b.apks.iter().zip(&sel).filter(|(_, s)| **s).map(|(a, _)| a).collect();
    for a in &chosen {
        println!("  [x] {} ({})", a.name, a.kind.label());
    }
    let out = out.unwrap_or_else(|| {
        let dir = inputs[0].parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let dir = if inputs[0].is_dir() { inputs[0].clone() } else { dir };
        dir.join(format!("{}_antisplit.apk", b.display_name()))
    });
    let key = if o.sign { Some(key_of(o)?) } else { None };
    merge::merge(&chosen, &out, &MergeOptions { sign: o.sign, compression: o.level, sign_pairip: false }, key.as_ref(), &log)
}

fn run_inner(args: &[String]) -> anyhow::Result<()> {
    let cmd = args[0].as_str();
    let o = parse(&args[1..])?;
    match cmd {
        "merge" => {
            if o.inputs.is_empty() {
                anyhow::bail!("no input given\n\n{HELP}");
            }
            merge_one(&o.inputs, &o, o.out.clone())
        }
        "batch" => {
            let dir = o.inputs.first().ok_or_else(|| anyhow::anyhow!("no folder given"))?;
            let mut ok = 0;
            let mut failed = 0;
            for e in std::fs::read_dir(dir)? {
                let p = e?.path();
                let ext = p.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                if ["apks", "xapk", "apkm"].contains(&ext.as_str()) {
                    println!("== {}", p.display());
                    match merge_one(&[p.clone()], &o, None) {
                        Ok(()) => ok += 1,
                        Err(e) => {
                            failed += 1;
                            eprintln!("Failed: {e:#}");
                        }
                    }
                }
            }
            println!("Batch finished: {ok} merged, {failed} failed");
            Ok(())
        }
        "sign" => {
            let input = o.inputs.first().ok_or_else(|| anyhow::anyhow!("no APK given"))?;
            let out = o.out.clone().unwrap_or_else(|| input.with_file_name(format!("{}_signed.apk", input.file_stem().unwrap_or_default().to_string_lossy())));
            let key = key_of(&o)?;
            sign::sign_apk(input, &out, &key, &log)?;
            println!("Saved {}", out.display());
            Ok(())
        }
        "info" => {
            let b = merge::load(&o.inputs, &log)?;
            for a in &b.apks {
                println!("{} [{}] {}", a.name, a.kind.label(), a.qualifier);
            }
            if let Some(base) = b.base() {
                let i = &base.info;
                println!("Package: {}\nVersion: {} ({})\nMin SDK: {}  Target SDK: {}", i.package, i.version_name, i.version_code, i.min_sdk, i.target_sdk);
            }
            Ok(())
        }
        _ => {
            println!("{HELP}");
            Ok(())
        }
    }
}
