//! Loading split bundles (APKS / XAPK / APKM / folders) and merging them into one APK.
use crate::arsc::Table;
use crate::axml::{self, ManifestInfo};
use crate::sign::{self, Key};
use crate::zipw::{copy_entry, is_signature_file, read_entry as zread, read_named, ZipOut};
use anyhow::{anyhow, bail, Context, Result};
use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

pub type Log<'a> = &'a (dyn Fn(String) + Sync);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Base,
    Abi,
    Density,
    Language,
    Feature,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Base => "Base",
            Kind::Abi => "Architecture",
            Kind::Density => "Screen density",
            Kind::Language => "Language",
            Kind::Feature => "Feature / other",
        }
    }
}

pub const ABIS: [&str; 7] = ["arm64_v8a", "armeabi_v7a", "armeabi", "x86_64", "x86", "mips64", "mips"];
pub const DENSITIES: [&str; 8] = ["ldpi", "mdpi", "tvdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi", "nodpi"];

#[derive(Clone, Debug)]
pub struct SplitApk {
    /// Name inside the archive or file name
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub info: ManifestInfo,
    pub kind: Kind,
    /// e.g. "arm64_v8a", "xxhdpi", "ar"
    pub qualifier: String,
}

pub struct Bundle {
    pub source: Vec<PathBuf>,
    pub apks: Vec<SplitApk>,
    pub _tmp: Option<tempfile::TempDir>,
}

impl Bundle {
    pub fn base(&self) -> Option<&SplitApk> {
        self.apks.iter().find(|a| a.kind == Kind::Base)
    }
    pub fn display_name(&self) -> String {
        let b = self.base();
        match b {
            Some(b) if !b.info.package.is_empty() => {
                if b.info.version_name.is_empty() {
                    b.info.package.clone()
                } else {
                    format!("{}_v{}", b.info.package, b.info.version_name)
                }
            }
            _ => self
                .source
                .first()
                .and_then(|p| p.file_stem())
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "merged".into()),
        }
    }
}

fn classify(name: &str, info: &ManifestInfo) -> (Kind, String) {
    let split = match &info.split {
        None => return (Kind::Base, String::new()),
        Some(s) => s.clone(),
    };
    let q = split
        .rsplit_once("config.")
        .map(|(_, q)| q.to_string())
        .unwrap_or_else(|| {
            let n = name.trim_end_matches(".apk");
            n.rsplit('.').next().unwrap_or(n).to_string()
        });
    let ql = q.to_ascii_lowercase();
    if ABIS.contains(&ql.as_str()) {
        (Kind::Abi, ql)
    } else if DENSITIES.contains(&ql.as_str()) {
        (Kind::Density, ql)
    } else if split.contains("config.")
        && (ql.len() == 2 || ql.len() == 3 || ql.contains('_') || ql.contains('-') || ql.starts_with("b+"))
    {
        (Kind::Language, ql)
    } else {
        (Kind::Feature, split)
    }
}

fn read_manifest(path: &Path) -> Result<ManifestInfo> {
    let mut ar = zip::ZipArchive::new(BufReader::new(File::open(path)?))?;
    let v = read_named(&mut ar, "AndroidManifest.xml").ok_or_else(|| anyhow!("no AndroidManifest.xml"))?;
    axml::info(&v)
}

fn is_plain_apk(path: &Path) -> bool {
    File::open(path)
        .ok()
        .and_then(|f| zip::ZipArchive::new(BufReader::new(f)).ok())
        .map(|mut a| a.by_name("AndroidManifest.xml").is_ok())
        .unwrap_or(false)
}

fn safe_name(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' { c } else { '_' }).collect()
}

/// Opens one or more inputs: an archive (.apks/.xapk/.apkm/.zip), a folder of APKs, or several APK files.
pub fn load(inputs: &[PathBuf], log: Log) -> Result<Bundle> {
    if inputs.is_empty() {
        bail!("No input selected");
    }
    let mut files: Vec<(String, PathBuf)> = vec![];
    let mut tmp = None;
    if inputs.len() == 1 && inputs[0].is_dir() {
        for e in std::fs::read_dir(&inputs[0])? {
            let p = e?.path();
            if p.extension().map_or(false, |x| x.eq_ignore_ascii_case("apk")) {
                files.push((p.file_name().unwrap().to_string_lossy().into(), p));
            }
        }
    } else if inputs.len() == 1 && !is_plain_apk(&inputs[0]) {
        let dir = tempfile::Builder::new().prefix("antisplit_").tempdir()?;
        let mut ar = zip::ZipArchive::new(BufReader::new(File::open(&inputs[0]).context("open archive")?))
            .context("The file is not a valid APKS/XAPK/APKM archive (encrypted APKM files are not supported)")?;
        let has_splits_dir = ar.file_names().any(|n| n.starts_with("splits/") && n.ends_with(".apk"));
        for i in 0..ar.len() {
            let (name, is_dir) = {
                let f = ar.by_index_raw(i)?;
                (f.name().to_string(), f.is_dir())
            };
            if has_splits_dir && (name.starts_with("standalones/") || name == "universal.apk") {
                log(format!("Skipping {name} (standalone variant)"));
                continue;
            }
            if is_dir {
                continue;
            }
            if !name.to_ascii_lowercase().ends_with(".apk") {
                log(format!("Skipping {name} (not an APK)"));
                continue;
            }
            let target = dir.path().join(format!("{i:03}_{}", safe_name(&name.replace('/', "_"))));
            std::fs::write(&target, zread(&mut ar, i)?)?;
            files.push((name, target));
        }
        tmp = Some(dir);
    } else {
        for p in inputs {
            files.push((p.file_name().unwrap_or_default().to_string_lossy().into(), p.clone()));
        }
    }
    if files.is_empty() {
        bail!("No APK files found in the selection");
    }
    let mut apks = vec![];
    for (name, path) in files {
        match read_manifest(&path) {
            Ok(info) => {
                let (kind, qualifier) = classify(&name, &info);
                let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                apks.push(SplitApk { name, path, size, info, kind, qualifier });
            }
            Err(e) => log(format!("Skipping {name}: {e}")),
        }
    }
    // bundletool archives contain the same split once per device variant: keep the first of each
    let mut seen_splits: HashSet<String> = HashSet::new();
    apks.sort_by(|a, b| a.name.cmp(&b.name));
    apks.retain(|a| {
        let key = a.info.split.clone().unwrap_or_else(|| "<base>".into());
        if seen_splits.insert(key) {
            true
        } else {
            log(format!("Skipping {} (duplicate variant)", a.name));
            false
        }
    });
    // only one base: prefer one named base.apk
    let bases: Vec<usize> = apks.iter().enumerate().filter(|(_, a)| a.kind == Kind::Base).map(|(i, _)| i).collect();
    if bases.len() > 1 {
        let keep = bases.iter().copied().find(|&i| apks[i].name.contains("base")).unwrap_or(bases[0]);
        for i in bases {
            if i != keep {
                apks[i].kind = Kind::Feature;
            }
        }
    }
    apks.sort_by_key(|a| (a.kind as u8, a.name.clone()));
    log(format!("Found {} APK files", apks.len()));
    Ok(Bundle { source: inputs.to_vec(), apks, _tmp: tmp })
}

#[derive(Clone, Debug)]
pub struct DeviceProfile {
    pub abi: String,
    pub density: String,
    pub languages: Vec<String>,
}

fn density_rank(d: &str) -> i32 {
    DENSITIES.iter().position(|x| *x == d).map(|i| i as i32).unwrap_or(5)
}

/// Picks the splits a device needs (mirrors the Android app's "select splits for device").
pub fn select_for_device(apks: &[SplitApk], p: &DeviceProfile) -> Vec<bool> {
    let abis: Vec<&str> = apks.iter().filter(|a| a.kind == Kind::Abi).map(|a| a.qualifier.as_str()).collect();
    let abi_pick = if abis.contains(&p.abi.as_str()) {
        Some(p.abi.clone())
    } else {
        let fallback: &[&str] = match p.abi.as_str() {
            "arm64_v8a" => &["armeabi_v7a", "armeabi"],
            "x86_64" => &["x86", "arm64_v8a", "armeabi_v7a"],
            "x86" => &["armeabi_v7a", "armeabi"],
            _ => &["armeabi"],
        };
        fallback.iter().find(|f| abis.contains(f)).map(|s| s.to_string()).or_else(|| abis.first().map(|s| s.to_string()))
    };
    let dens: Vec<&str> = apks.iter().filter(|a| a.kind == Kind::Density).map(|a| a.qualifier.as_str()).collect();
    let want = density_rank(&p.density);
    let dens_pick = dens
        .iter()
        .min_by_key(|d| {
            let r = density_rank(d);
            // prefer exact, then higher, then lower
            if r >= want { (r - want) * 2 } else { (want - r) * 2 + 1 }
        })
        .map(|s| s.to_string());
    let langs: Vec<String> = p.languages.iter().map(|l| l.trim().to_ascii_lowercase()).filter(|l| !l.is_empty()).collect();
    apks.iter()
        .map(|a| match a.kind {
            Kind::Base | Kind::Feature => true,
            Kind::Abi => abi_pick.as_deref() == Some(a.qualifier.as_str()),
            Kind::Density => dens_pick.as_deref() == Some(a.qualifier.as_str()),
            Kind::Language => {
                let q = a.qualifier.replace('-', "_");
                let lang = q.trim_start_matches("b+").split(['_', '+']).next().unwrap_or("");
                langs.is_empty() || langs.iter().any(|l| l == &q || l == lang)
            }
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct MergeOptions {
    pub sign: bool,
    pub compression: u32,
    pub sign_pairip: bool,
}

pub fn has_pairip(apks: &[&SplitApk]) -> bool {
    apks.iter().any(|a| {
        File::open(&a.path)
            .ok()
            .and_then(|f| zip::ZipArchive::new(BufReader::new(f)).ok())
            .map(|ar| ar.file_names().any(|n| n.starts_with("lib/") && n.ends_with("/libpairipcore.so")))
            .unwrap_or(false)
    })
}

/// Merges the selected APKs into `output`.
pub fn merge(selected: &[&SplitApk], output: &Path, opts: &MergeOptions, key: Option<&Key>, log: Log) -> Result<()> {
    let base = selected
        .iter()
        .find(|a| a.kind == Kind::Base)
        .ok_or_else(|| anyhow!("The base APK is missing - it must be selected"))?;
    let mut list: Vec<&SplitApk> = selected.to_vec();
    if !list.iter().any(|a| a.kind == Kind::Abi) {
        log("Note: no architecture split selected - native libraries may be missing".into());
    }
    list.retain(|a| !std::ptr::eq(*a, *base));
    log(format!("Base: {} ({})", base.name, base.info.package));

    let mut base_ar = zip::ZipArchive::new(BufReader::new(File::open(&base.path)?))?;
    let read_entry = |ar: &mut zip::ZipArchive<BufReader<File>>, n: &str| -> Option<Vec<u8>> {
        read_named(ar, n)
    };
    let manifest = read_entry(&mut base_ar, "AndroidManifest.xml").ok_or_else(|| anyhow!("base has no manifest"))?;
    let mut table = match read_entry(&mut base_ar, "resources.arsc") {
        Some(d) => Some(Table::parse(&d).context("reading base resources.arsc")?),
        None => None,
    };
    log("Merging resources...".into());
    for s in &list {
        let mut ar = zip::ZipArchive::new(BufReader::new(File::open(&s.path)?))?;
        if let Some(d) = read_entry(&mut ar, "resources.arsc") {
            let t = Table::parse(&d).with_context(|| format!("reading resources of {}", s.name))?;
            match table.as_mut() {
                Some(b) => b.merge(t),
                None => table = Some(t),
            }
            log(format!("  + resources from {}", s.name));
        }
    }

    log("Removing split information from the manifest...".into());
    let san = axml::sanitize(&manifest)?;
    for l in &san.log {
        log(format!("  {l}"));
    }
    let mut skip: HashSet<String> = HashSet::new();
    if let Some(t) = table.as_mut() {
        for r in &san.split_resources {
            for p in t.string_values(*r) {
                log(format!("  Removed split list file {p}"));
                skip.insert(p);
            }
            t.remove_resource(*r);
        }
    }

    log("Writing APK...".into());
    let unsigned = if opts.sign { output.with_extension("merge.tmp") } else { output.to_path_buf() };
    {
        let mut out = ZipOut::create(&unsigned, opts.compression)?;
        out.add_bytes("AndroidManifest.xml", &san.data, true)?;
        if let Some(t) = &table {
            let data = t.write();
            log(format!("  resources.arsc: {} entries, {} KB", t.entry_count(), data.len() / 1024));
            out.add_bytes("resources.arsc", &data, false)?;
        }
        let copy_all = |ar: &mut zip::ZipArchive<BufReader<File>>, out: &mut ZipOut| -> Result<usize> {
            let mut n = 0;
            for i in 0..ar.len() {
                let (name, dir) = {
                    let f = ar.by_index_raw(i)?;
                    (f.name().to_string(), f.is_dir())
                };
                if dir
                    || name == "AndroidManifest.xml"
                    || name == "resources.arsc"
                    || is_signature_file(&name)
                    || skip.contains(&name)
                    || out.contains(&name)
                {
                    continue;
                }
                copy_entry(out, ar, i, &name)?;
                n += 1;
            }
            Ok(n)
        };
        let n = copy_all(&mut base_ar, &mut out)?;
        log(format!("  {n} files from {}", base.name));
        for s in &list {
            let mut ar = zip::ZipArchive::new(BufReader::new(File::open(&s.path)?))?;
            let n = copy_all(&mut ar, &mut out)?;
            log(format!("  {n} files from {}", s.name));
        }
        out.finish()?;
    }
    if opts.sign {
        let pairip = has_pairip(selected);
        if pairip && !opts.sign_pairip {
            log("WARNING: this app uses Google Play integrity protection (pairip). Re-signing makes it crash, so the APK was left unsigned.".into());
            std::fs::rename(&unsigned, output)?;
        } else {
            log("Signing...".into());
            let builtin;
            let key = match key {
                Some(k) => k,
                None => {
                    builtin = Key::builtin()?;
                    &builtin
                }
            };
            let r = sign::sign_apk(&unsigned, output, key, log);
            let _ = std::fs::remove_file(&unsigned);
            r?;
        }
    }
    let size = std::fs::metadata(output).map(|m| m.len()).unwrap_or(0);
    log(format!("Done: {} ({:.1} MB)", output.display(), size as f64 / 1048576.0));
    Ok(())
}
