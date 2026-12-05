//! Binary AndroidManifest.xml reader and split-information remover.
use crate::bin::*;
use crate::strpool::StringPool;
use anyhow::{bail, Result};

pub const ID_NAME: u32 = 0x0101_0003;
pub const ID_VALUE: u32 = 0x0101_0024;
pub const ID_RESOURCE: u32 = 0x0101_0025;
const ID_VERSION_CODE: u32 = 0x0101_021b;
const ID_VERSION_NAME: u32 = 0x0101_021c;
const ID_MIN_SDK: u32 = 0x0101_020c;
const ID_TARGET_SDK: u32 = 0x0101_0270;
const ID_LABEL: u32 = 0x0101_0001;

/// Attributes describing split delivery that break installation of a merged APK.
const REMOVE_IDS: [u32; 4] = [0x0101_064e, 0x0101_064f, 0x0101_04ea, 0x0101_0591];
const REMOVE_NAMES: [&str; 4] = ["requiredSplitTypes", "splitTypes", "extractNativeLibs", "isSplitRequired"];
const REMOVE_META: [&str; 5] = [
    "com.android.vending.splits.required",
    "com.android.vending.splits",
    "com.android.stamp.source",
    "com.android.stamp.type",
    "com.android.vending.derived.apk.id",
];

#[derive(Clone, Debug, Default)]
pub struct ManifestInfo {
    pub package: String,
    pub version_code: String,
    pub version_name: String,
    pub split: Option<String>,
    pub min_sdk: String,
    pub target_sdk: String,
    pub label: String,
    pub permissions: Vec<String>,
}

struct Attr {
    raw: Vec<u8>,
    name: u32,
    raw_value: u32,
    t: u8,
    d: u32,
}

struct Doc<'a> {
    data: &'a [u8],
    pool: StringPool,
    resmap: Vec<u32>,
    /// offset of the first node after pool and resource map
    nodes_start: usize,
    pool_range: (usize, usize),
}

impl<'a> Doc<'a> {
    fn parse(data: &'a [u8]) -> Result<Doc<'a>> {
        if u16_at(data, 0)? != 0x0003 {
            bail!("AndroidManifest.xml is not a binary XML file");
        }
        let hs = u16_at(data, 2)? as usize;
        let mut o = hs;
        let mut pool = StringPool::default();
        let mut resmap = vec![];
        let mut pool_range = (0, 0);
        while o + 8 <= data.len() {
            let ty = u16_at(data, o)?;
            let size = u32_at(data, o + 4)? as usize;
            if size < 8 {
                bail!("corrupt manifest");
            }
            match ty {
                0x0001 => {
                    pool = StringPool::parse(slice(data, o, size)?)?;
                    pool_range = (o, o + size);
                }
                0x0180 => {
                    let n = (size - 8) / 4;
                    for i in 0..n {
                        resmap.push(u32_at(data, o + 8 + i * 4)?);
                    }
                }
                _ => break,
            }
            o += size;
        }
        Ok(Doc { data, pool, resmap, nodes_start: o, pool_range })
    }

    fn str(&self, i: u32) -> String {
        self.pool.get(i).unwrap_or("").to_string()
    }

    fn attrs(&self, c: &[u8]) -> Result<Vec<Attr>> {
        let ext = 16;
        let start = u16_at(c, ext + 8)? as usize;
        let asize = u16_at(c, ext + 10)? as usize;
        let count = u16_at(c, ext + 12)? as usize;
        let mut v = vec![];
        for i in 0..count {
            let o = ext + start + i * asize;
            let raw = slice(c, o, asize)?.to_vec();
            v.push(Attr {
                name: u32_at(&raw, 4)?,
                raw_value: u32_at(&raw, 8)?,
                t: raw[15],
                d: u32_at(&raw, 16)?,
                raw,
            });
        }
        Ok(v)
    }

    fn res_id(&self, a: &Attr) -> u32 {
        self.resmap.get(a.name as usize).copied().unwrap_or(0)
    }

    fn attr_name(&self, a: &Attr) -> String {
        self.str(a.name)
    }

    fn value_string(&self, a: &Attr) -> String {
        if a.raw_value != 0xFFFF_FFFF {
            return self.str(a.raw_value);
        }
        match a.t {
            0x03 => self.str(a.d),
            0x10 => (a.d as i32).to_string(),
            0x11 => format!("0x{:x}", a.d),
            0x12 => (a.d != 0).to_string(),
            0x01 => format!("@0x{:08x}", a.d),
            _ => a.d.to_string(),
        }
    }

    fn find(&self, attrs: &[Attr], id: u32, name: &str) -> Option<String> {
        attrs
            .iter()
            .find(|a| {
                let rid = self.res_id(a);
                (id != 0 && rid == id) || (rid == 0 && self.attr_name(a) == name)
            })
            .map(|a| self.value_string(a))
    }
}

pub fn info(data: &[u8]) -> Result<ManifestInfo> {
    let doc = Doc::parse(data)?;
    let mut info = ManifestInfo::default();
    let mut o = doc.nodes_start;
    while o + 8 <= data.len() {
        let ty = u16_at(data, o)?;
        let size = u32_at(data, o + 4)? as usize;
        if size < 8 {
            break;
        }
        if ty == 0x0102 {
            let c = slice(data, o, size)?;
            let name = doc.str(u32_at(c, 20)?);
            let attrs = doc.attrs(c)?;
            match name.as_str() {
                "manifest" => {
                    info.package = doc.find(&attrs, 0, "package").unwrap_or_default();
                    info.version_code = doc.find(&attrs, ID_VERSION_CODE, "versionCode").unwrap_or_default();
                    info.version_name = doc.find(&attrs, ID_VERSION_NAME, "versionName").unwrap_or_default();
                    info.split = attrs
                        .iter()
                        .find(|a| doc.res_id(a) == 0 && doc.attr_name(a) == "split")
                        .map(|a| doc.value_string(a));
                }
                "uses-sdk" => {
                    info.min_sdk = doc.find(&attrs, ID_MIN_SDK, "minSdkVersion").unwrap_or_default();
                    info.target_sdk = doc.find(&attrs, ID_TARGET_SDK, "targetSdkVersion").unwrap_or_default();
                }
                "application" => {
                    info.label = doc.find(&attrs, ID_LABEL, "label").unwrap_or_default();
                }
                "uses-permission" => {
                    if let Some(p) = doc.find(&attrs, ID_NAME, "name") {
                        info.permissions.push(p);
                    }
                }
                _ => {}
            }
        }
        o += size;
    }
    Ok(info)
}

pub struct Sanitized {
    pub data: Vec<u8>,
    pub log: Vec<String>,
    /// Resource ids referenced by removed split meta-data (e.g. res/xml/splits0.xml)
    pub split_resources: Vec<u32>,
}

/// Removes split delivery information so the merged APK installs on every device.
pub fn sanitize(data: &[u8]) -> Result<Sanitized> {
    let doc = Doc::parse(data)?;
    let mut log = vec![];
    let mut split_resources = vec![];
    let mut nodes: Vec<u8> = Vec::with_capacity(data.len());
    let mut stack: Vec<String> = vec![];
    let mut skip_depth: Option<usize> = None;
    let mut o = doc.nodes_start;
    while o + 8 <= data.len() {
        let ty = u16_at(data, o)?;
        let size = u32_at(data, o + 4)? as usize;
        if size < 8 {
            break;
        }
        let c = slice(data, o, size)?;
        o += size;
        match ty {
            0x0102 => {
                let name = doc.str(u32_at(c, 20)?);
                let parent = stack.last().cloned().unwrap_or_default();
                stack.push(name.clone());
                if skip_depth.is_some() {
                    continue;
                }
                let attrs = doc.attrs(c)?;
                if name == "meta-data" && parent == "application" {
                    let mname = doc.find(&attrs, ID_NAME, "name").unwrap_or_default();
                    if REMOVE_META.contains(&mname.as_str()) {
                        if mname == "com.android.vending.splits" {
                            for a in &attrs {
                                let rid = doc.res_id(a);
                                if (rid == ID_VALUE || rid == ID_RESOURCE) && a.t == 0x01 {
                                    split_resources.push(a.d);
                                }
                            }
                        }
                        log.push(format!("Removed <meta-data name=\"{mname}\">"));
                        skip_depth = Some(stack.len());
                        continue;
                    }
                }
                if name == "manifest" || name == "application" {
                    let keep: Vec<usize> = (0..attrs.len())
                        .filter(|&i| {
                            let a = &attrs[i];
                            let rid = doc.res_id(a);
                            let an = doc.attr_name(a);
                            let remove = REMOVE_IDS.contains(&rid) || (rid == 0 && REMOVE_NAMES.contains(&an.as_str()));
                            if remove {
                                log.push(format!("Removed attribute {an} from <{name}>"));
                            }
                            !remove
                        })
                        .collect();
                    if keep.len() != attrs.len() {
                        nodes.extend(rebuild_element(c, &attrs, &keep)?);
                        continue;
                    }
                }
                nodes.extend_from_slice(c);
            }
            0x0103 => {
                let depth = stack.len();
                stack.pop();
                if let Some(d) = skip_depth {
                    if d == depth {
                        skip_depth = None;
                    }
                    continue;
                }
                nodes.extend_from_slice(c);
            }
            _ => {
                if skip_depth.is_none() {
                    nodes.extend_from_slice(c);
                }
            }
        }
    }
    let hs = u16_at(data, 2)? as usize;
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&data[..hs]);
    out.extend_from_slice(&data[hs..doc.nodes_start]);
    out.extend(nodes);
    let total = out.len() as u32;
    out.set32(4, total);
    let _ = doc.pool_range;
    Ok(Sanitized { data: out, log, split_resources })
}

fn rebuild_element(c: &[u8], attrs: &[Attr], keep: &[usize]) -> Result<Vec<u8>> {
    let ext = 16;
    let start = u16_at(c, ext + 8)? as usize;
    let fix = |idx: u16| -> u16 {
        if idx == 0 {
            return 0;
        }
        match keep.iter().position(|&k| k == idx as usize - 1) {
            Some(p) => p as u16 + 1,
            None => 0,
        }
    };
    let mut out = c[..ext + start].to_vec();
    let count = keep.len() as u16;
    out[ext + 12..ext + 14].copy_from_slice(&count.to_le_bytes());
    for (off, _) in [(14usize, 0), (16, 0), (18, 0)] {
        let v = u16_at(c, ext + off)?;
        out[ext + off..ext + off + 2].copy_from_slice(&fix(v).to_le_bytes());
    }
    for &k in keep {
        out.extend_from_slice(&attrs[k].raw);
    }
    let size = out.len() as u32;
    out.set32(4, size);
    Ok(out)
}
