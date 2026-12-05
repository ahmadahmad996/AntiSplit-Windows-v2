//! Binary XML (AndroidManifest.xml, res/*.xml) <-> readable XML text, for the APK editor.
use crate::bin::*;
use crate::strpool::{write_pool, StringPool};
use anyhow::{anyhow, bail, Result};
use std::collections::HashMap;

pub const ANDROID_NS: &str = "http://schemas.android.com/apk/res/android";

/// Common android: attribute resource ids, used for attributes that are added by hand.
const KNOWN: &[(&str, u32)] = &[
    ("label", 0x01010001), ("icon", 0x01010002), ("name", 0x01010003), ("manageSpaceActivity", 0x01010004),
    ("allowClearUserData", 0x01010005), ("permission", 0x01010006), ("readPermission", 0x01010007),
    ("writePermission", 0x01010008), ("protectionLevel", 0x01010009), ("permissionGroup", 0x0101000a),
    ("sharedUserId", 0x0101000b), ("hasCode", 0x0101000c), ("persistent", 0x0101000d), ("enabled", 0x0101000e),
    ("debuggable", 0x0101000f), ("exported", 0x01010010), ("process", 0x01010011), ("taskAffinity", 0x01010012),
    ("multiprocess", 0x01010013), ("finishOnTaskLaunch", 0x01010014), ("clearTaskOnLaunch", 0x01010015),
    ("stateNotNeeded", 0x01010016), ("excludeFromRecents", 0x01010017), ("authorities", 0x01010018),
    ("syncable", 0x01010019), ("initOrder", 0x0101001a), ("grantUriPermissions", 0x0101001b),
    ("priority", 0x0101001c), ("launchMode", 0x0101001d), ("screenOrientation", 0x0101001e),
    ("configChanges", 0x0101001f), ("description", 0x01010020), ("targetPackage", 0x01010021),
    ("handleProfiling", 0x01010022), ("functionalTest", 0x01010023), ("value", 0x01010024),
    ("resource", 0x01010025), ("mimeType", 0x01010026), ("scheme", 0x01010027), ("host", 0x01010028),
    ("port", 0x01010029), ("path", 0x0101002a), ("pathPrefix", 0x0101002b), ("pathPattern", 0x0101002c),
    ("action", 0x0101002d), ("data", 0x0101002e), ("targetClass", 0x0101002f), ("theme", 0x01010000),
    ("alwaysRetainTaskState", 0x01010203), ("allowTaskReparenting", 0x01010204), ("minSdkVersion", 0x0101020c),
    ("versionCode", 0x0101021b), ("versionName", 0x0101021c), ("windowSoftInputMode", 0x0101022b),
    ("noHistory", 0x0101022d), ("targetSdkVersion", 0x01010270), ("maxSdkVersion", 0x01010271),
    ("installLocation", 0x010102b7), ("allowBackup", 0x01010280), ("largeHeap", 0x0101035a),
    ("hardwareAccelerated", 0x010102d3), ("required", 0x0101028e), ("glEsVersion", 0x01010281),
    ("logo", 0x010102be), ("supportsRtl", 0x010103af), ("usesCleartextTraffic", 0x010104ec),
    ("roundIcon", 0x0101052c), ("networkSecurityConfig", 0x01010527), ("extractNativeLibs", 0x010104ea),
    ("fullBackupContent", 0x010104eb), ("resizeableActivity", 0x010104f6), ("compileSdkVersion", 0x01010572),
    ("compileSdkVersionCodename", 0x01010573), ("appComponentFactory", 0x0101057a),
    ("requestLegacyExternalStorage", 0x01010603), ("dataExtractionRules", 0x0101068b),
    ("foregroundServiceType", 0x01010599), ("isSplitRequired", 0x01010591), ("usesPermissionFlags", 0x01010681),
    ("drawable", 0x01010199), ("color", 0x010101a5), ("tag", 0x010101a6), ("autoVerify", 0x010104ee),
    ("directBootAware", 0x010104fd), ("defaultToDeviceProtectedStorage", 0x01010504),
];

/// Attributes that are always text, even when the value looks like a number.
const STRING_ATTRS: &[&str] = &["versionName", "name", "process", "taskAffinity", "authorities", "permission",
    "scheme", "host", "path", "pathPrefix", "pathPattern", "mimeType", "targetPackage", "sharedUserId",
    "readPermission", "writePermission", "port", "compileSdkVersionCodename", "targetActivity", "appComponentFactory"];

#[derive(Clone)]
struct Parsed {
    pool: StringPool,
    resmap: Vec<u32>,
    nodes_start: usize,
}

fn parse(data: &[u8]) -> Result<Parsed> {
    if u16_at(data, 0)? != 0x0003 {
        bail!("not a binary XML file");
    }
    let hs = u16_at(data, 2)? as usize;
    let mut o = hs;
    let mut pool = StringPool::default();
    let mut resmap = vec![];
    while o + 8 <= data.len() {
        let ty = u16_at(data, o)?;
        let size = u32_at(data, o + 4)? as usize;
        if size < 8 { bail!("corrupt binary XML"); }
        match ty {
            0x0001 => pool = StringPool::parse(slice(data, o, size)?)?,
            0x0180 => {
                for i in 0..(size - 8) / 4 {
                    resmap.push(u32_at(data, o + 8 + i * 4)?);
                }
            }
            _ => break,
        }
        o += size;
    }
    Ok(Parsed { pool, resmap, nodes_start: o })
}

pub fn is_binary_xml(data: &[u8]) -> bool {
    data.len() > 8 && data[0] == 3 && data[1] == 0 && data[2] == 8 && data[3] == 0
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\n', "&#10;")
}

fn fmt_value(p: &Parsed, raw: u32, t: u8, d: u32) -> String {
    if raw != 0xFFFF_FFFF {
        return p.pool.get(raw).unwrap_or("").to_string();
    }
    match t {
        0x03 => p.pool.get(d).unwrap_or("").to_string(),
        0x01 => format!("@0x{d:08x}"),
        0x02 => format!("?0x{d:08x}"),
        0x10 => (d as i32).to_string(),
        0x11 => format!("0x{d:x}"),
        0x12 => (d != 0).to_string(),
        0x1c..=0x1f => format!("#{d:08x}"),
        0x04 => format!("{}", f32::from_bits(d)),
        0x05 | 0x06 => {
            let units: [&str; 6] = if t == 0x05 { ["px", "dp", "sp", "pt", "in", "mm"] } else { ["%", "%p", "", "", "", ""] };
            let mult = [1.0 / 256.0, 1.0 / 32768.0, 1.0 / 8388608.0, 1.0 / 2147483648.0][((d >> 4) & 3) as usize];
            let v = ((d & 0xffff_ff00) as i32) as f64 * mult;
            format!("{}{}", (v * 10000.0).round() / 10000.0, units.get((d & 0xf) as usize).copied().unwrap_or(""))
        }
        0x00 => String::new(),
        _ => format!("0x{d:x}"),
    }
}

/// Decodes binary XML into indented text.
pub fn decode(data: &[u8]) -> Result<String> {
    let p = parse(data)?;
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    let mut ns_pending: Vec<(String, String)> = vec![];
    let mut prefixes: HashMap<String, String> = HashMap::new();
    let mut depth = 0usize;
    let mut o = p.nodes_start;
    let s = |i: u32| p.pool.get(i).unwrap_or("").to_string();
    while o + 8 <= data.len() {
        let ty = u16_at(data, o)?;
        let size = u32_at(data, o + 4)? as usize;
        if size < 8 { break; }
        let c = slice(data, o, size)?;
        o += size;
        match ty {
            0x0100 => {
                let (pre, uri) = (s(u32_at(c, 16)?), s(u32_at(c, 20)?));
                prefixes.insert(uri.clone(), pre.clone());
                ns_pending.push((pre, uri));
            }
            0x0102 => {
                let name = s(u32_at(c, 20)?);
                let start = u16_at(c, 24)? as usize;
                let asize = u16_at(c, 26)? as usize;
                let count = u16_at(c, 28)? as usize;
                out.push_str(&"    ".repeat(depth));
                out.push('<');
                out.push_str(&name);
                for (pre, uri) in ns_pending.drain(..) {
                    out.push_str(&format!(" xmlns:{pre}=\"{}\"", esc(&uri)));
                }
                for i in 0..count {
                    let a = 16 + start + i * asize;
                    let ns = u32_at(c, a)?;
                    let an = u32_at(c, a + 4)?;
                    let raw = u32_at(c, a + 8)?;
                    let t = *c.get(a + 15).ok_or_else(|| anyhow!("bad attribute"))?;
                    let d = u32_at(c, a + 16)?;
                    let mut aname = s(an);
                    if aname.is_empty() {
                        // obfuscated manifests strip attribute names: fall back to the resource id
                        aname = p.resmap.get(an as usize).and_then(|id| KNOWN.iter().find(|k| k.1 == *id)).map(|k| k.0.to_string()).unwrap_or_else(|| format!("attr_{an}"));
                    }
                    let full = if ns != 0xFFFF_FFFF {
                        let uri = s(ns);
                        format!("{}:{aname}", prefixes.get(&uri).cloned().unwrap_or_else(|| "android".into()))
                    } else {
                        aname
                    };
                    out.push_str(&format!("\n{}    {full}=\"{}\"", "    ".repeat(depth), esc(&fmt_value(&p, raw, t, d))));
                }
                out.push_str(">\n");
                depth += 1;
            }
            0x0103 => {
                depth = depth.saturating_sub(1);
                out.push_str(&"    ".repeat(depth));
                out.push_str(&format!("</{}>\n", s(u32_at(c, 20)?)));
            }
            0x0104 => {
                out.push_str(&"    ".repeat(depth));
                out.push_str(&esc(&s(u32_at(c, 16)?)));
                out.push('\n');
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Builds binary XML from text. `original` (the file being edited) supplies attribute ids and value types.
pub fn encode(text: &str, original: Option<&[u8]>) -> Result<Vec<u8>> {
    let doc = roxmltree::Document::parse(text).map_err(|e| anyhow!("XML error: {e}"))?;
    // knowledge from the original file
    let mut ids: HashMap<String, u32> = KNOWN.iter().map(|(n, i)| (n.to_string(), *i)).collect();
    let mut types: HashMap<String, u8> = HashMap::new();
    if let Some(orig) = original {
        if let Ok(p) = parse(orig) {
            for (i, id) in p.resmap.iter().enumerate() {
                if let Some(n) = p.pool.get(i as u32) {
                    if !n.is_empty() { ids.insert(n.to_string(), *id); }
                }
            }
            let mut o = p.nodes_start;
            while o + 8 <= orig.len() {
                let (Ok(ty), Ok(size)) = (u16_at(orig, o), u32_at(orig, o + 4)) else { break };
                let size = size as usize;
                if size < 8 { break; }
                if ty == 0x0102 {
                    if let Ok(c) = slice(orig, o, size) {
                        let start = u16_at(c, 24).unwrap_or(20) as usize;
                        let asize = u16_at(c, 26).unwrap_or(20) as usize;
                        let count = u16_at(c, 28).unwrap_or(0) as usize;
                        for i in 0..count {
                            let a = 16 + start + i * asize;
                            if let (Ok(an), Some(t)) = (u32_at(c, a + 4), c.get(a + 15)) {
                                if let Some(n) = p.pool.get(an) {
                                    let raw = u32_at(c, a + 8).unwrap_or(0);
                                    types.insert(n.to_string(), if raw != 0xFFFF_FFFF { 0x03 } else { *t });
                                }
                            }
                        }
                    }
                }
                o += size;
            }
        }
    }

    // string pool: attribute names with resource ids first
    let mut strings: Vec<String> = vec![];
    let mut resmap: Vec<u32> = vec![];
    let mut index: HashMap<String, u32> = HashMap::new();
    let mut attr_index: HashMap<String, u32> = HashMap::new();
    for n in doc.descendants().filter(|n| n.is_element()) {
        for a in n.attributes() {
            if a.namespace() == Some(ANDROID_NS) {
                if let Some(id) = ids.get(a.name()) {
                    if !attr_index.contains_key(a.name()) {
                        attr_index.insert(a.name().to_string(), strings.len() as u32);
                        strings.push(a.name().to_string());
                        resmap.push(*id);
                    }
                }
            }
        }
    }
    let mut intern = |s: &str, strings: &mut Vec<String>| -> u32 {
        if let Some(i) = index.get(s) { return *i; }
        let i = strings.len() as u32;
        strings.push(s.to_string());
        index.insert(s.to_string(), i);
        i
    };

    let mut body: Vec<u8> = vec![];
    let root = doc.root_element();
    let namespaces: Vec<(String, String)> = root.namespaces().filter_map(|n| n.name().map(|p| (p.to_string(), n.uri().to_string()))).collect();
    for (pre, uri) in &namespaces {
        let (pi, ui) = (intern(pre, &mut strings), intern(uri, &mut strings));
        node(&mut body, 0x0100, 1, &[pi, ui]);
    }

    fn node(out: &mut Vec<u8>, ty: u16, line: u32, payload: &[u32]) {
        out.p16(ty);
        out.p16(16);
        out.p32(16 + 4 * payload.len() as u32);
        out.p32(line);
        out.p32(0xFFFF_FFFF);
        for v in payload { out.p32(*v); }
    }

    fn walk(
        n: roxmltree::Node, body: &mut Vec<u8>, strings: &mut Vec<String>, attr_index: &HashMap<String, u32>,
        types: &HashMap<String, u8>, intern: &mut dyn FnMut(&str, &mut Vec<String>) -> u32, doc: &roxmltree::Document,
    ) -> Result<()> {
        let line = doc.text_pos_at(n.range().start).row;
        let ns_of = |uri: Option<&str>, strings: &mut Vec<String>, intern: &mut dyn FnMut(&str, &mut Vec<String>) -> u32| -> u32 {
            uri.map(|u| intern(u, strings)).unwrap_or(0xFFFF_FFFF)
        };
        let ens = ns_of(n.tag_name().namespace(), strings, intern);
        let ename = intern(n.tag_name().name(), strings);
        let mut attrs: Vec<(u32, u32, u32, u32, u8, u32)> = vec![]; // sort key, ns, name, raw, type, data
        let (mut id_i, mut class_i, mut style_i) = (0u16, 0u16, 0u16);
        for a in n.attributes() {
            let android = a.namespace() == Some(ANDROID_NS);
            let nsi = ns_of(a.namespace(), strings, intern);
            let (namei, key) = match attr_index.get(a.name()).filter(|_| android) {
                Some(i) => (*i, *i),
                None => {
                    let i = intern(a.name(), strings);
                    (i, 0x1000_0000 + i)
                }
            };
            let v = a.value();
            let hint = types.get(a.name()).copied();
            let force_string = hint == Some(0x03) || (!android && hint.is_none()) || (hint.is_none() && STRING_ATTRS.contains(&a.name()));
            let (t, d) = if force_string { (0x03, u32::MAX) } else { typed(v, hint) };
            let (raw, t, d) = if t == 0x03 {
                let si = intern(v, strings);
                (si, 0x03, si)
            } else {
                (0xFFFF_FFFF, t, d)
            };
            attrs.push((key, nsi, namei, raw, t, d));
        }
        attrs.sort_by_key(|a| a.0);
        for (k, a) in attrs.iter().enumerate() {
            if a.1 == 0xFFFF_FFFF {
                match strings[a.2 as usize].as_str() {
                    "id" => id_i = k as u16 + 1,
                    "class" => class_i = k as u16 + 1,
                    "style" => style_i = k as u16 + 1,
                    _ => {}
                }
            }
        }
        let mut c: Vec<u8> = vec![];
        c.p16(0x0102);
        c.p16(16);
        c.p32(0);
        c.p32(line);
        c.p32(0xFFFF_FFFF);
        c.p32(ens);
        c.p32(ename);
        c.p16(20);
        c.p16(20);
        c.p16(attrs.len() as u16);
        c.p16(id_i);
        c.p16(class_i);
        c.p16(style_i);
        for a in &attrs {
            c.p32(a.1);
            c.p32(a.2);
            c.p32(a.3);
            c.p16(8);
            c.push(0);
            c.push(a.4);
            c.p32(a.5);
        }
        let len = c.len() as u32;
        c.set32(4, len);
        body.extend(c);
        for ch in n.children() {
            if ch.is_element() {
                walk(ch, body, strings, attr_index, types, intern, doc)?;
            } else if ch.is_text() {
                let t = ch.text().unwrap_or("").trim();
                if !t.is_empty() {
                    let si = intern(t, strings);
                    body.p16(0x0104);
                    body.p16(16);
                    body.p32(28);
                    body.p32(line);
                    body.p32(0xFFFF_FFFF);
                    body.p32(si);
                    body.p16(8);
                    body.push(0);
                    body.push(0x03);
                    body.p32(si);
                }
            }
        }
        body.p16(0x0103);
        body.p16(16);
        body.p32(24);
        body.p32(line);
        body.p32(0xFFFF_FFFF);
        body.p32(ens);
        body.p32(ename);
        Ok(())
    }
    walk(root, &mut body, &mut strings, &attr_index, &types, &mut intern, &doc)?;
    for (pre, uri) in namespaces.iter().rev() {
        let (pi, ui) = (intern(pre, &mut strings), intern(uri, &mut strings));
        node(&mut body, 0x0101, 1, &[pi, ui]);
    }

    let pool = write_pool(&strings, &[]);
    let mut out: Vec<u8> = vec![];
    out.p16(0x0003);
    out.p16(8);
    out.p32(0);
    out.extend(pool);
    out.p16(0x0180);
    out.p16(8);
    out.p32(8 + 4 * resmap.len() as u32);
    for id in &resmap { out.p32(*id); }
    out.extend(body);
    let len = out.len() as u32;
    out.set32(4, len);
    Ok(out)
}

fn typed(v: &str, hint: Option<u8>) -> (u8, u32) {
    let v = v.trim();
    if let Some(h) = v.strip_prefix("@0x").or_else(|| v.strip_prefix("@0X")) {
        if let Ok(d) = u32::from_str_radix(h, 16) { return (0x01, d); }
    }
    if let Some(h) = v.strip_prefix("?0x") {
        if let Ok(d) = u32::from_str_radix(h, 16) { return (0x02, d); }
    }
    if v == "true" || v == "false" {
        return (0x12, if v == "true" { 0xFFFF_FFFF } else { 0 });
    }
    if let Some(h) = v.strip_prefix('#') {
        if let Ok(d) = u32::from_str_radix(h, 16) {
            return match h.len() { 8 => (0x1c, d), 6 => (0x1d, d | 0xff00_0000), _ => (0x03, 0) };
        }
    }
    if let Some(h) = v.strip_prefix("0x") {
        if let Ok(d) = u32::from_str_radix(h, 16) { return (hint.filter(|t| *t == 0x10).unwrap_or(0x11), d); }
    }
    for (units, ty) in [(&["px", "dp", "dip", "sp", "pt", "in", "mm"][..], 0x05u8), (&["%p", "%"][..], 0x06u8)] {
        for (ui, u) in units.iter().enumerate() {
            if let Some(num) = v.strip_suffix(u) {
                if let Ok(f) = num.parse::<f64>() {
                    let unit = if ty == 0x05 { [0, 1, 1, 2, 3, 4, 5][ui] } else { [1, 0][ui] };
                    let (radix, shift) = if f.fract() == 0.0 && f.abs() < 8388608.0 { (0u32, 0) } else { (1u32, 7) };
                    let m = (f * (1u64 << shift) as f64).round() as i32 as u32 & 0x00ff_ffff;
                    return (ty, (m << 8) | (radix << 4) | unit);
                }
            }
        }
    }
    if let Ok(i) = v.parse::<i64>() {
        if hint == Some(0x04) { return (0x04, (i as f32).to_bits()); }
        return (0x10, i as i32 as u32);
    }
    if let Ok(f) = v.parse::<f32>() { return (0x04, f.to_bits()); }
    (0x03, 0)
}

/// Attribute value (as resource id) of the first matching element, e.g. application icon.
pub fn find_ref(data: &[u8], element: &str, attr_id: u32) -> Option<u32> {
    let p = parse(data).ok()?;
    let mut o = p.nodes_start;
    while o + 8 <= data.len() {
        let ty = u16_at(data, o).ok()?;
        let size = u32_at(data, o + 4).ok()? as usize;
        if size < 8 { break; }
        if ty == 0x0102 {
            let c = slice(data, o, size).ok()?;
            let name = p.pool.get(u32_at(c, 20).ok()?).unwrap_or("");
            if element.is_empty() || name == element {
                let start = u16_at(c, 24).ok()? as usize;
                let asize = u16_at(c, 26).ok()? as usize;
                for i in 0..u16_at(c, 28).ok()? as usize {
                    let a = 16 + start + i * asize;
                    let an = u32_at(c, a + 4).ok()?;
                    if p.resmap.get(an as usize) == Some(&attr_id) && *c.get(a + 15)? == 0x01 {
                        return u32_at(c, a + 16).ok();
                    }
                }
            }
        }
        o += size;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_keeps_types() {
        let xml = r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.example.app" android:versionCode="12" android:versionName="1">
  <application android:icon="@0x7f0d0000" android:debuggable="true" android:label="My app"/>
</manifest>"#;
        let bin = encode(xml, None).unwrap();
        assert!(is_binary_xml(&bin));
        let text = decode(&bin).unwrap();
        assert!(text.contains("package=\"com.example.app\""));
        assert!(text.contains("android:versionCode=\"12\""));
        assert!(text.contains("android:versionName=\"1\""));
        assert!(text.contains("android:debuggable=\"true\""));
        assert_eq!(find_ref(&bin, "application", 0x01010002), Some(0x7f0d0000));
        let info = crate::axml::info(&bin).unwrap();
        assert_eq!(info.package, "com.example.app");
        assert_eq!(info.version_code, "12");
        // re-encoding with the original keeps everything
        let again = encode(&text, Some(&bin)).unwrap();
        assert_eq!(decode(&again).unwrap(), text);
    }
}
