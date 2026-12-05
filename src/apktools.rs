//! APK editor (list / read / replace / delete / add entries and save), app icon extraction
//! and protection / encryption detection.
use crate::arsc::Table;
use crate::axmltext;
use crate::sign::{self, Key};
use crate::zipw::{copy_entry, is_signature_file, read_entry, read_named, ZipOut};
use anyhow::{anyhow, Context, Result};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

type Ar = zip::ZipArchive<BufReader<File>>;

fn open(path: &Path) -> Result<Ar> {
    Ok(zip::ZipArchive::new(BufReader::new(File::open(path).context("open file")?)).context("not a valid APK / ZIP file")?)
}

#[derive(Clone)]
pub struct EntryInfo {
    pub name: String,
    pub size: u64,
    pub index: usize,
}

#[derive(Clone)]
pub enum Change {
    Put(Vec<u8>),
    Delete,
}

#[derive(Clone)]
pub struct ApkEdit {
    pub path: PathBuf,
    pub entries: Vec<EntryInfo>,
    /// pending changes by entry name (also new files)
    pub changes: BTreeMap<String, Change>,
}

impl ApkEdit {
    pub fn open(path: &Path) -> Result<ApkEdit> {
        let mut ar = open(path)?;
        let mut entries = vec![];
        for i in 0..ar.len() {
            let f = ar.by_index_raw(i)?;
            if f.is_dir() {
                continue;
            }
            entries.push(EntryInfo { name: f.name().to_string(), size: f.size(), index: i });
        }
        Ok(ApkEdit { path: path.to_path_buf(), entries, changes: BTreeMap::new() })
    }

    /// Current content of an entry (pending change if any).
    pub fn read(&self, name: &str) -> Result<Vec<u8>> {
        match self.changes.get(name) {
            Some(Change::Put(d)) => return Ok(d.clone()),
            Some(Change::Delete) => return Err(anyhow!("{name} is deleted")),
            None => {}
        }
        let e = self.entries.iter().find(|e| e.name == name).ok_or_else(|| anyhow!("{name} not found"))?;
        read_entry(&mut open(&self.path)?, e.index)
    }

    pub fn original(&self, name: &str) -> Option<Vec<u8>> {
        let e = self.entries.iter().find(|e| e.name == name)?;
        read_entry(&mut open(&self.path).ok()?, e.index).ok()
    }

    /// All names, including newly added files, sorted with AndroidManifest.xml first.
    pub fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = self.entries.iter().map(|e| e.name.clone()).collect();
        for k in self.changes.keys() {
            if !v.contains(k) {
                v.push(k.clone());
            }
        }
        v.sort_by_key(|n| (n != "AndroidManifest.xml", n.to_ascii_lowercase()));
        v
    }

    /// Writes the edited APK. Signature files are dropped when signing.
    pub fn save(&self, output: &Path, sign_it: bool, key: Option<&Key>, level: u32, log: &dyn Fn(String)) -> Result<()> {
        let tmp = if sign_it { output.with_extension("edit.tmp") } else { output.to_path_buf() };
        {
            let mut ar = open(&self.path)?;
            let mut out = ZipOut::create(&tmp, level)?;
            let mut order: Vec<String> = self.entries.iter().map(|e| e.name.clone()).collect();
            order.sort_by_key(|n| n != "AndroidManifest.xml");
            for name in &order {
                if (sign_it && is_signature_file(name)) || out.contains(name) {
                    continue;
                }
                match self.changes.get(name) {
                    Some(Change::Delete) => continue,
                    Some(Change::Put(d)) => out.add_bytes(name, d, should_compress(name))?,
                    None => {
                        let e = self.entries.iter().find(|e| &e.name == name).unwrap();
                        copy_entry(&mut out, &mut ar, e.index, name)?;
                    }
                }
            }
            for (name, c) in &self.changes {
                if let Change::Put(d) = c {
                    if !out.contains(name) {
                        out.add_bytes(name, d, should_compress(name))?;
                    }
                }
            }
            out.finish()?;
        }
        if sign_it {
            let builtin;
            let key = match key {
                Some(k) => k,
                None => {
                    builtin = Key::builtin()?;
                    &builtin
                }
            };
            let r = sign::sign_apk(&tmp, output, key, log);
            let _ = std::fs::remove_file(&tmp);
            r?;
        }
        Ok(())
    }
}

fn should_compress(name: &str) -> bool {
    !(name == "resources.arsc" || name.ends_with(".so") || name.ends_with(".png") || name.ends_with(".jpg") || name.ends_with(".webp") || name.ends_with(".mp3") || name.ends_with(".ogg"))
}

/// Text shown in the editor for an entry, or None for binary content.
pub fn as_text(name: &str, data: &[u8]) -> Option<String> {
    if axmltext::is_binary_xml(data) {
        return axmltext::decode(data).ok();
    }
    let textual = [".xml", ".json", ".txt", ".properties", ".MF", ".SF", ".html", ".htm", ".js", ".css", ".yml", ".yaml", ".cfg", ".ini", ".kotlin_builtins", ".version", ".pro", ".csv", ".smali", ".md"];
    let by_ext = textual.iter().any(|e| name.ends_with(e));
    let s = std::str::from_utf8(data).ok()?;
    let printable = s.chars().take(4000).all(|c| !c.is_control() || c == '\n' || c == '\r' || c == '\t');
    if (by_ext || printable) && data.len() < 8 << 20 {
        Some(s.to_string())
    } else {
        None
    }
}

/// Converts edited text back to the entry's format (binary XML stays binary XML).
pub fn from_text(original: &[u8], text: &str) -> Result<Vec<u8>> {
    if axmltext::is_binary_xml(original) {
        axmltext::encode(text, Some(original))
    } else {
        Ok(text.as_bytes().to_vec())
    }
}

// ---------------------------------------------------------------- icon

fn density_rank(path: &str) -> i32 {
    for (i, d) in ["xxxhdpi", "xxhdpi", "xhdpi", "hdpi", "mdpi", "ldpi"].iter().enumerate() {
        if path.contains(&format!("-{d}")) {
            return 10 - i as i32;
        }
    }
    if path.contains("anydpi") { 0 } else { 2 }
}

/// Icon image bytes (PNG / WebP) of the app in one APK or a set of split APKs (base first).
pub fn app_icon(apks: &[PathBuf]) -> Option<Vec<u8>> {
    let mut archives: Vec<Ar> = apks.iter().filter_map(|p| open(p).ok()).collect();
    let manifest = archives.iter_mut().find_map(|a| read_named(a, "AndroidManifest.xml"))?;
    let tables: Vec<Option<Table>> = archives.iter_mut().map(|a| read_named(a, "resources.arsc").and_then(|d| Table::parse(&d).ok())).collect();
    let resolve = |id: u32| -> Vec<String> { tables.iter().flatten().flat_map(|t| t.string_values(id)).collect() };
    let mut ids: Vec<u32> = vec![];
    for a in [0x0101052c, 0x01010002] {
        if let Some(i) = axmltext::find_ref(&manifest, "application", a) {
            ids.push(i);
        }
    }
    let mut candidates: Vec<String> = vec![];
    for id in ids {
        for p in resolve(id) {
            candidates.push(p);
        }
    }
    // adaptive icons: use the foreground layer
    let mut extra = vec![];
    for c in candidates.iter().filter(|c| c.ends_with(".xml")) {
        if let Some(x) = archives.iter_mut().find_map(|a| read_named(a, c)) {
            for el in ["foreground", "background"] {
                if let Some(id) = axmltext::find_ref(&x, el, 0x01010199) {
                    extra.extend(resolve(id));
                }
            }
        }
    }
    candidates.extend(extra);
    let mut best: Option<(i32, Vec<u8>)> = None;
    fn consider(best: &mut Option<(i32, Vec<u8>)>, path: &str, data: Vec<u8>, bonus: i32) {
        let r = density_rank(path) + bonus;
        if best.as_ref().map_or(true, |(b, _)| r > *b) {
            *best = Some((r, data));
        }
    }
    for c in candidates.iter().filter(|c| c.ends_with(".png") || c.ends_with(".webp")) {
        if let Some(d) = archives.iter_mut().find_map(|a| read_named(a, c)) {
            consider(&mut best, c, d, 100);
        }
    }
    if best.is_none() {
        // fallback: launcher-looking images
        for a in archives.iter_mut() {
            let names: Vec<String> = a.file_names().filter(|n| (n.contains("ic_launcher") || n.contains("app_icon") || n.contains("/icon")) && (n.ends_with(".png") || n.ends_with(".webp")) && !n.contains("foreground") && !n.contains("background")).map(|s| s.to_string()).collect();
            for n in names {
                if let Some(d) = read_named(a, &n) {
                    consider(&mut best, &n, d, 0);
                }
            }
        }
    }
    best.map(|b| b.1)
}

// ---------------------------------------------------------------- detection

#[derive(Default, Clone)]
pub struct Report {
    pub pairip: bool,
    pub pairip_evidence: Vec<String>,
    pub protections: Vec<String>,
    pub encryption: Vec<String>,
    pub frameworks: Vec<String>,
    pub signatures: Vec<String>,
    pub notes: Vec<String>,
}

const LIBS: &[(&str, &str)] = &[
    ("libjiagu", "360 Jiagu"), ("libprotectClass", "360 Jiagu (old)"), ("libshell", "Tencent Legu"),
    ("libxgVipSecurity", "Tencent Legu"), ("libtup.so", "Tencent Legu"), ("libsecexe", "Bangcle"),
    ("libsecmain", "Bangcle"), ("libDexHelper", "SecNeo / Bangcle"), ("libexecmain", "Ijiami"),
    ("libexec.so", "Ijiami"), ("libbaiduprotect", "Baidu Protect"), ("libmobisec", "Alibaba Mobisec"),
    ("libsgmain", "Alibaba Security Guard"), ("libsgsecuritybody", "Alibaba Security Guard"),
    ("libddog", "Nagapt"), ("libegis", "Payegis"), ("libnqshield", "NQ Shield"), ("libvirbox", "Virbox Protector"),
    ("libdexprotector", "DexProtector"), ("libdpboot", "DexProtector"), ("libcovault-appsec", "AppSealing"),
    ("libapproov", "Approov"), ("libliapp", "LIAPP"), ("libAppGuard", "AppGuard"), ("libnesec", "NetEase Yidun"),
    ("libkwscmm", "Kiwisec"), ("libitsec", "ITSec / Aiqiyi"), ("libfakejni", "Unknown packer"),
    ("libmmkcc", "Unknown packer"), ("libdexjni", "Unknown packer"), ("libtosprotection", "Tencent ACE / TP"),
    ("libtersafe", "Tencent TP (anti-cheat)"), ("libanogs", "Tencent ACE (anti-cheat)"), ("libNetHTProtect", "NetEase HTProtect"),
    ("libarm.so", "Arxan (possible)"), ("libpromon", "Promon Shield"), ("libshield", "Promon Shield (possible)"),
    ("libappdome", "Appdome"), ("libloader.so", "Appdome (possible)"), ("libGuardIT", "GuardIT"),
];

const DEX_MARKERS: &[(&str, &str)] = &[
    ("Lcom/pairip/", "pairip"), ("Lcom/stub/StubApp", "360 Jiagu"), ("Lcom/tencent/StubShell", "Tencent Legu"),
    ("Lcom/secneo/apkwrapper", "SecNeo / Bangcle"), ("Lcom/bangcle/", "Bangcle"), ("Ls/h/e/l/l/", "Ijiami"),
    ("Lcom/baidu/protect/", "Baidu Protect"), ("Lcom/ali/mobisecenhance", "Alibaba Mobisec"),
    ("Lcom/shell/SuperApplication", "Kiwisec"), ("Lcom/inka/appsealing", "AppSealing"),
    ("Lcom/criticalblue/approov", "Approov"), ("Lcom/lockincomp/liapp", "LIAPP"), ("Lcom/guardsquare/dexguard", "DexGuard"),
    ("Lcom/promon/", "Promon Shield"), ("Lcom/wrapper/proxyapplication", "Unknown wrapper"),
    ("Lcom/google/android/play/core/integrity", "Play Integrity API"), ("Lcom/google/android/gms/safetynet", "SafetyNet attestation"),
    ("Lcom/scottyab/rootbeer", "RootBeer root detection"), ("Lcom/github/megatronking/stringfog", "StringFog (string encryption)"),
    ("Lcom/licel/", "DexProtector / Licel"), ("Lcom/appdome/", "Appdome"),
];

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn entropy(d: &[u8]) -> f64 {
    let mut c = [0u64; 256];
    for b in d.iter().take(1 << 20) {
        c[*b as usize] += 1;
    }
    let n = d.len().min(1 << 20) as f64;
    c.iter().filter(|v| **v > 0).map(|v| {
        let p = *v as f64 / n;
        -p * p.log2()
    }).sum()
}

fn sig_block_schemes(path: &Path) -> Vec<String> {
    let mut out = vec![];
    let Ok(mut f) = File::open(path) else { return out };
    let Ok(len) = f.seek(SeekFrom::End(0)) else { return out };
    // find end of central directory
    let tail = len.min(66_000);
    let mut buf = vec![0u8; tail as usize];
    if f.seek(SeekFrom::Start(len - tail)).is_err() || f.read_exact(&mut buf).is_err() {
        return out;
    }
    let Some(pos) = (0..buf.len().saturating_sub(22)).rev().find(|&i| buf[i..i + 4] == [0x50, 0x4b, 0x05, 0x06]) else { return out };
    let cd = u32::from_le_bytes(buf[pos + 16..pos + 20].try_into().unwrap()) as u64;
    if cd < 32 {
        return out;
    }
    let mut foot = [0u8; 24];
    if f.seek(SeekFrom::Start(cd - 24)).is_err() || f.read_exact(&mut foot).is_err() || &foot[8..] != b"APK Sig Block 42" {
        return out;
    }
    let size = u64::from_le_bytes(foot[..8].try_into().unwrap());
    if size > cd || size > 64 << 20 {
        return out;
    }
    let mut block = vec![0u8; size as usize - 24];
    if f.seek(SeekFrom::Start(cd - size)).is_err() || f.read_exact(&mut block).is_err() {
        return out;
    }
    let mut o = 0;
    while o + 12 <= block.len() {
        let l = u64::from_le_bytes(block[o..o + 8].try_into().unwrap()) as usize;
        let id = u32::from_le_bytes(block[o + 8..o + 12].try_into().unwrap());
        match id {
            0x7109871a => out.push("v2".into()),
            0xf05368c0 => out.push("v3".into()),
            0x1b93ad61 => out.push("v3.1".into()),
            0x6dff800d => out.push("source stamp".into()),
            _ => {}
        }
        if l == 0 { break; }
        o += 8 + l;
    }
    out
}

fn push(v: &mut Vec<String>, s: impl Into<String>) {
    let s = s.into();
    if !v.contains(&s) {
        v.push(s);
    }
}

/// Scans one APK (or every APK of a bundle) for protections, encryption and signatures.
pub fn detect(apks: &[PathBuf], log: &dyn Fn(String)) -> Result<Report> {
    let mut r = Report::default();
    for path in apks {
        let mut ar = open(path)?;
        let names: Vec<String> = ar.file_names().map(|s| s.to_string()).collect();
        let mut encrypted_entries = 0;
        for i in 0..ar.len() {
            if let Ok(f) = ar.by_index_raw(i) {
                if f.encrypted() {
                    encrypted_entries += 1;
                }
            }
        }
        if encrypted_entries > 0 {
            push(&mut r.encryption, format!("{encrypted_entries} ZIP entries marked as encrypted"));
        }
        for n in &names {
            let file = n.rsplit('/').next().unwrap_or(n);
            if n.starts_with("lib/") {
                if file == "libpairipcore.so" {
                    r.pairip = true;
                    push(&mut r.pairip_evidence, n.clone());
                }
                for (m, label) in LIBS {
                    if file.starts_with(m) {
                        push(&mut r.protections, format!("{label}  ({file})"));
                    }
                }
                match file {
                    "libflutter.so" => push(&mut r.frameworks, "Flutter"),
                    "libapp.so" if names.iter().any(|x| x.ends_with("libflutter.so")) => push(&mut r.frameworks, "Flutter (AOT code in libapp.so)"),
                    "libil2cpp.so" => push(&mut r.frameworks, "Unity (IL2CPP)"),
                    "libmono.so" | "libmonosgen-2.0.so" => push(&mut r.frameworks, "Mono / Xamarin / Unity Mono"),
                    "libunity.so" => push(&mut r.frameworks, "Unity"),
                    "libreactnativejni.so" | "libhermes.so" => push(&mut r.frameworks, "React Native"),
                    "libcocos2dcpp.so" | "libcocos.so" => push(&mut r.frameworks, "Cocos"),
                    "libgodot_android.so" => push(&mut r.frameworks, "Godot"),
                    "libUE4.so" | "libUnreal.so" => push(&mut r.frameworks, "Unreal Engine"),
                    _ => {}
                }
            }
            if n.starts_with("assets/") {
                let low = file.to_ascii_lowercase();
                if low.starts_with("libjiagu") || low == "ijiami.dat" || low.contains("secdata") || low == "classes.jar" || low.ends_with(".dex.jar") {
                    push(&mut r.protections, format!("Packed code in assets  ({file})"));
                }
                if low == "index.android.bundle" {
                    push(&mut r.frameworks, "React Native (JS bundle)");
                }
            }
            if n.ends_with("global-metadata.dat") {
                if let Some(d) = read_named(&mut ar, n) {
                    if d.len() >= 4 && d[..4] != [0xAF, 0x1B, 0xB1, 0xFA] {
                        push(&mut r.encryption, "Unity IL2CPP metadata is encrypted or modified");
                    } else {
                        push(&mut r.notes, "Unity IL2CPP metadata is not encrypted");
                    }
                }
            }
            if n.starts_with("META-INF/") && (n.ends_with(".RSA") || n.ends_with(".DSA") || n.ends_with(".EC")) {
                push(&mut r.signatures, format!("v1 (JAR)  {}", file));
            }
        }
        // dex files
        let dex: Vec<String> = names.iter().filter(|n| !n.contains('/') && n.ends_with(".dex")).cloned().collect();
        if dex.is_empty() && names.iter().any(|n| n == "AndroidManifest.xml") && apks.len() == 1 {
            push(&mut r.encryption, "No classes.dex: code is hidden or loaded at runtime");
        }
        let mut short = 0usize;
        let mut total = 0usize;
        for d in &dex {
            log(format!("Scanning {d}…"));
            let Some(data) = read_named(&mut ar, d) else { continue };
            if !data.starts_with(b"dex\n") {
                push(&mut r.encryption, format!("{d} is encrypted (no DEX header)"));
                continue;
            }
            if entropy(&data) > 7.6 {
                push(&mut r.encryption, format!("{d} has very high entropy (possibly encrypted payload)"));
            }
            for (m, label) in DEX_MARKERS {
                if contains(&data, m.as_bytes()) {
                    if *label == "pairip" {
                        r.pairip = true;
                        push(&mut r.pairip_evidence, format!("{d}: com.pairip classes"));
                    } else if label.contains("Integrity") || label.contains("SafetyNet") || label.contains("RootBeer") {
                        push(&mut r.notes, label.to_string());
                    } else {
                        push(&mut r.protections, label.to_string());
                    }
                }
            }
            // obfuscation heuristic: count type descriptors like "La/b;" or "Lx/y/z;"
            for w in data.windows(6) {
                if w[0] == b'L' && w[2] == b'/' && w[1].is_ascii_lowercase() && w[3].is_ascii_lowercase() && (w[4] == b';' || (w[4] == b'/' || w[4].is_ascii_lowercase() && w[5] == b';')) {
                    short += 1;
                }
                if w[0] == b'L' && w[5] == b';' {
                    total += 1;
                }
            }
        }
        if short > 300 {
            push(&mut r.protections, format!("Code obfuscation (ProGuard / R8 style, {short} short class names)"));
        }
        let _ = total;
        for s in sig_block_schemes(path) {
            push(&mut r.signatures, s);
        }
    }
    if r.pairip {
        push(&mut r.protections, "Pairip (Google Play integrity / license check)");
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn bad_checksum_is_read_and_repaired_and_pairip_found() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("in.apk");
        let manifest = axmltext::encode(r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="a.b" android:versionCode="1" android:versionName="1.0"><application/></manifest>"#, None).unwrap();
        {
            let mut z = ZipOut::create(&src, 6).unwrap();
            z.add_raw("AndroidManifest.xml", 0, 0xDEADBEEF, manifest.len() as u64, manifest.len() as u64, &mut manifest.as_slice()).unwrap();
            let so = b"fake";
            z.add_raw("lib/arm64-v8a/libpairipcore.so", 0, 1, 4, 4, &mut &so[..]).unwrap();
            z.finish().unwrap();
        }
        // the strict reader complains about the checksum
        let mut ar = zip::ZipArchive::new(File::open(&src).unwrap()).unwrap();
        let mut v = vec![];
        assert!(ar.by_name("AndroidManifest.xml").unwrap().read_to_end(&mut v).is_err());
        // the editor reads it anyway and saving repairs it
        let mut e = ApkEdit::open(&src).unwrap();
        let text = as_text("AndroidManifest.xml", &e.read("AndroidManifest.xml").unwrap()).unwrap();
        let edited = from_text(&manifest, &text.replace("a.b", "x.y")).unwrap();
        e.changes.insert("AndroidManifest.xml".into(), Change::Put(edited));
        let out = dir.path().join("out.apk");
        e.save(&out, false, None, 6, &|_| {}).unwrap();
        let mut ar = zip::ZipArchive::new(File::open(&out).unwrap()).unwrap();
        for i in 0..ar.len() {
            let mut v = vec![];
            ar.by_index(i).unwrap().read_to_end(&mut v).unwrap();
        }
        let mut m = vec![];
        ar.by_name("AndroidManifest.xml").unwrap().read_to_end(&mut m).unwrap();
        assert_eq!(crate::axml::info(&m).unwrap().package, "x.y");
        let r = detect(&[src], &|_| {}).unwrap();
        assert!(r.pairip);
    }
}
