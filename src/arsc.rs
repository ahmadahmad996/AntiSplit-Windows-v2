//! resources.arsc (ResTable) parser, merger and writer.
//!
//! Config splits carry extra configurations (densities, languages, ABIs) of the
//! base package's resources. Merging adds their type chunks to the base package,
//! re-indexing the global, key and type string pools.
use crate::bin::*;
use crate::strpool::{write_pool, Span, StringPool};
use anyhow::{bail, Result};
use std::collections::{BTreeMap, HashMap};

const RES_STRING: u8 = 0x03;

#[derive(Clone, Copy, Debug)]
pub struct Val {
    pub t: u8,
    pub d: u32,
}

#[derive(Clone, Debug)]
pub enum EntryVal {
    Simple(Val),
    Complex { parent: u32, maps: Vec<(u32, Val)> },
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub flags: u16,
    pub key: u32,
    pub val: EntryVal,
}

#[derive(Clone, Debug)]
pub struct TypeChunk {
    pub config: Vec<u8>,
    pub entries: Vec<Option<Entry>>,
}

#[derive(Clone, Debug, Default)]
pub struct Spec {
    pub flags: Vec<u32>,
    pub types: Vec<TypeChunk>,
}

#[derive(Clone, Debug)]
pub struct Package {
    pub id: u32,
    pub name: Vec<u8>,
    pub types: Vec<String>,
    pub keys: Vec<String>,
    pub specs: BTreeMap<u8, Spec>,
    pub other: Vec<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PoolStr {
    pub s: String,
    pub spans: Vec<Span>,
}

#[derive(Clone, Debug)]
pub struct Table {
    pub pool: Vec<PoolStr>,
    pub packages: Vec<Package>,
}

impl Entry {
    fn vals_mut(&mut self) -> Vec<&mut Val> {
        match &mut self.val {
            EntryVal::Simple(v) => vec![v],
            EntryVal::Complex { maps, .. } => maps.iter_mut().map(|(_, v)| v).collect(),
        }
    }
}

fn parse_entry(d: &[u8], o: usize) -> Result<Entry> {
    let sz = u16_at(d, o)?;
    let fl = u16_at(d, o + 2)?;
    let key = u32_at(d, o + 4)?;
    if fl & 0x0008 != 0 {
        // compact entry: key in size field, type in flags high byte, data in key field
        return Ok(Entry {
            flags: fl & 0x00f7,
            key: sz as u32,
            val: EntryVal::Simple(Val { t: (fl >> 8) as u8, d: key }),
        });
    }
    if fl & 0x0001 != 0 {
        let parent = u32_at(d, o + 8)?;
        let count = u32_at(d, o + 12)? as usize;
        let mut maps = Vec::with_capacity(count.min(4096));
        let mut p = o + sz as usize;
        for _ in 0..count {
            let name = u32_at(d, p)?;
            let t = *d.get(p + 7).ok_or_else(|| anyhow::anyhow!("bad map"))?;
            let v = u32_at(d, p + 8)?;
            maps.push((name, Val { t, d: v }));
            p += 12;
        }
        Ok(Entry { flags: fl, key, val: EntryVal::Complex { parent, maps } })
    } else {
        let p = o + sz as usize;
        let t = *d.get(p + 3).ok_or_else(|| anyhow::anyhow!("bad value"))?;
        let v = u32_at(d, p + 4)?;
        Ok(Entry { flags: fl, key, val: EntryVal::Simple(Val { t, d: v }) })
    }
}

fn parse_type(d: &[u8]) -> Result<(u8, TypeChunk)> {
    let hs = u16_at(d, 2)? as usize;
    let id = d[8];
    let flags = d[9];
    let count = u32_at(d, 12)? as usize;
    let entries_start = u32_at(d, 16)? as usize;
    let config = slice(d, 20, hs.saturating_sub(20))?.to_vec();
    let mut entries: Vec<Option<Entry>> = Vec::new();
    if flags & 0x01 != 0 {
        for i in 0..count {
            let idx = u16_at(d, hs + i * 4)? as usize;
            let off = u16_at(d, hs + i * 4 + 2)? as usize * 4;
            if entries.len() <= idx {
                entries.resize(idx + 1, None);
            }
            entries[idx] = Some(parse_entry(d, entries_start + off)?);
        }
    } else {
        entries.reserve(count);
        for i in 0..count {
            let off = if flags & 0x02 != 0 {
                let v = u16_at(d, hs + i * 2)?;
                if v == 0xFFFF { None } else { Some(v as usize * 4) }
            } else {
                let v = u32_at(d, hs + i * 4)?;
                if v == 0xFFFF_FFFF { None } else { Some(v as usize) }
            };
            entries.push(match off {
                Some(o) => Some(parse_entry(d, entries_start + o)?),
                None => None,
            });
        }
    }
    Ok((id, TypeChunk { config, entries }))
}

fn parse_package(d: &[u8]) -> Result<Package> {
    let hs = u16_at(d, 2)? as usize;
    let id = u32_at(d, 8)?;
    let name = slice(d, 12, 256)?.to_vec();
    let type_off = u32_at(d, 268)? as usize;
    let key_off = u32_at(d, 276)? as usize;
    let types = if type_off > 0 && type_off < d.len() {
        StringPool::parse(&d[type_off..])?.strings
    } else {
        vec![]
    };
    let keys = if key_off > 0 && key_off < d.len() {
        StringPool::parse(&d[key_off..])?.strings
    } else {
        vec![]
    };
    let mut pkg = Package { id, name, types, keys, specs: BTreeMap::new(), other: vec![] };
    let mut o = hs;
    while o + 8 <= d.len() {
        let ty = u16_at(d, o)?;
        let size = u32_at(d, o + 4)? as usize;
        if size < 8 {
            bail!("corrupt chunk in package");
        }
        let c = slice(d, o, size)?;
        match ty {
            0x0001 => {}
            0x0202 => {
                let tid = c[8];
                let n = u32_at(c, 12)? as usize;
                let shs = u16_at(c, 2)? as usize;
                let mut flags = Vec::with_capacity(n);
                for i in 0..n {
                    flags.push(u32_at(c, shs + i * 4)?);
                }
                let spec = pkg.specs.entry(tid).or_default();
                merge_flags(&mut spec.flags, &flags);
            }
            0x0201 => {
                let (tid, t) = parse_type(c)?;
                pkg.specs.entry(tid).or_default().types.push(t);
            }
            _ => pkg.other.push(c.to_vec()),
        }
        o += size;
    }
    Ok(pkg)
}

fn merge_flags(dst: &mut Vec<u32>, src: &[u32]) {
    if dst.len() < src.len() {
        dst.resize(src.len(), 0);
    }
    for (i, f) in src.iter().enumerate() {
        dst[i] |= f;
    }
}

impl Table {
    pub fn parse(d: &[u8]) -> Result<Table> {
        if u16_at(d, 0)? != 0x0002 {
            bail!("resources.arsc has an unknown format");
        }
        let hs = u16_at(d, 2)? as usize;
        let size = (u32_at(d, 4)? as usize).min(d.len());
        let mut pool = vec![];
        let mut packages = vec![];
        let mut o = hs;
        while o + 8 <= size {
            let ty = u16_at(d, o)?;
            let csize = u32_at(d, o + 4)? as usize;
            if csize < 8 {
                bail!("corrupt resources.arsc");
            }
            let c = slice(d, o, csize)?;
            match ty {
                0x0001 => {
                    let p = StringPool::parse(c)?;
                    pool = p
                        .strings
                        .iter()
                        .enumerate()
                        .map(|(i, s)| PoolStr {
                            s: s.clone(),
                            spans: p.styles.get(i).cloned().unwrap_or_default(),
                        })
                        .collect();
                }
                0x0200 => packages.push(parse_package(c)?),
                _ => {}
            }
            o += csize;
        }
        Ok(Table { pool, packages })
    }

    fn for_each_val(&mut self, mut f: impl FnMut(&mut Val)) {
        for p in &mut self.packages {
            for spec in p.specs.values_mut() {
                for t in &mut spec.types {
                    for e in t.entries.iter_mut().flatten() {
                        for v in e.vals_mut() {
                            f(v);
                        }
                    }
                }
            }
        }
    }

    pub fn entry_count(&self) -> usize {
        self.packages
            .iter()
            .flat_map(|p| p.specs.values())
            .flat_map(|s| s.types.iter())
            .map(|t| t.entries.iter().filter(|e| e.is_some()).count())
            .sum()
    }

    /// Merges a split's resource table into this (base) table.
    pub fn merge(&mut self, mut split: Table) {
        // 1. global string pool
        let mut map: HashMap<PoolStr, u32> = HashMap::new();
        let mut merged: Vec<PoolStr> = Vec::with_capacity(self.pool.len() + split.pool.len());
        let mut intern = |s: &PoolStr, merged: &mut Vec<PoolStr>| -> u32 {
            if let Some(&i) = map.get(s) {
                return i;
            }
            let i = merged.len() as u32;
            merged.push(s.clone());
            map.insert(s.clone(), i);
            i
        };
        let base_remap: Vec<u32> = self.pool.iter().map(|s| intern(s, &mut merged)).collect();
        let split_remap: Vec<u32> = split.pool.iter().map(|s| intern(s, &mut merged)).collect();
        self.for_each_val(|v| {
            if v.t == RES_STRING {
                if let Some(&n) = base_remap.get(v.d as usize) {
                    v.d = n;
                }
            }
        });
        split.for_each_val(|v| {
            if v.t == RES_STRING {
                if let Some(&n) = split_remap.get(v.d as usize) {
                    v.d = n;
                }
            }
        });
        self.pool = merged;

        // 2. packages
        for sp in split.packages {
            match self.packages.iter_mut().find(|p| p.id == sp.id) {
                Some(bp) => merge_package(bp, sp),
                None => self.packages.push(sp),
            }
        }
    }

    /// File paths referenced by a resource id (all configurations).
    pub fn string_values(&self, resid: u32) -> Vec<String> {
        let (pid, tid, eid) = (resid >> 24, ((resid >> 16) & 0xff) as u8, (resid & 0xffff) as usize);
        let mut out = vec![];
        for p in self.packages.iter().filter(|p| p.id == pid) {
            if let Some(spec) = p.specs.get(&tid) {
                for t in &spec.types {
                    if let Some(Some(Entry { val: EntryVal::Simple(v), .. })) = t.entries.get(eid) {
                        if v.t == RES_STRING {
                            if let Some(s) = self.pool.get(v.d as usize) {
                                out.push(s.s.clone());
                            }
                        }
                    }
                }
            }
        }
        out
    }

    pub fn remove_resource(&mut self, resid: u32) {
        let (pid, tid, eid) = (resid >> 24, ((resid >> 16) & 0xff) as u8, (resid & 0xffff) as usize);
        for p in self.packages.iter_mut().filter(|p| p.id == pid) {
            if let Some(spec) = p.specs.get_mut(&tid) {
                for t in &mut spec.types {
                    if let Some(e) = t.entries.get_mut(eid) {
                        *e = None;
                    }
                }
            }
        }
    }

    pub fn write(&self) -> Vec<u8> {
        // Styled strings must come first in the pool.
        let mut order: Vec<usize> = (0..self.pool.len()).filter(|&i| !self.pool[i].spans.is_empty()).collect();
        let styled_n = order.len();
        order.extend((0..self.pool.len()).filter(|&i| self.pool[i].spans.is_empty()));
        let mut new_index = vec![0u32; self.pool.len()];
        let mut strings: Vec<String> = Vec::with_capacity(order.len());
        for (n, &i) in order.iter().enumerate() {
            new_index[i] = n as u32;
            strings.push(self.pool[i].s.clone());
        }
        let mut plain: HashMap<String, u32> = HashMap::new();
        for (n, s) in strings.iter().enumerate().skip(styled_n) {
            plain.entry(s.clone()).or_insert(n as u32);
        }
        let mut styles: Vec<Vec<(u32, u32, u32)>> = Vec::with_capacity(styled_n);
        for &i in &order[..styled_n] {
            let mut v = vec![];
            for sp in &self.pool[i].spans {
                let idx = match plain.get(&sp.name) {
                    Some(&x) => x,
                    None => {
                        let x = strings.len() as u32;
                        strings.push(sp.name.clone());
                        plain.insert(sp.name.clone(), x);
                        x
                    }
                };
                v.push((idx, sp.first, sp.last));
            }
            styles.push(v);
        }
        let pool = write_pool(&strings, &styles);
        let mut pkgs = Vec::new();
        for p in &self.packages {
            pkgs.extend(write_package(p, &new_index));
        }
        let mut out = Vec::with_capacity(12 + pool.len() + pkgs.len());
        out.p16(0x0002);
        out.p16(12);
        out.p32((12 + pool.len() + pkgs.len()) as u32);
        out.p32(self.packages.len() as u32);
        out.extend(pool);
        out.extend(pkgs);
        out
    }
}

fn merge_package(b: &mut Package, mut s: Package) {
    let mut keymap: HashMap<String, u32> = HashMap::new();
    for (i, k) in b.keys.iter().enumerate() {
        keymap.entry(k.clone()).or_insert(i as u32);
    }
    let key_remap: Vec<u32> = s
        .keys
        .iter()
        .map(|k| match keymap.get(k) {
            Some(&i) => i,
            None => {
                let i = b.keys.len() as u32;
                b.keys.push(k.clone());
                keymap.insert(k.clone(), i);
                i
            }
        })
        .collect();
    for (i, name) in s.types.iter().enumerate() {
        if i >= b.types.len() {
            b.types.push(name.clone());
        } else if b.types[i].is_empty() || b.types[i].starts_with('?') {
            b.types[i] = name.clone();
        }
    }
    for (tid, sspec) in std::mem::take(&mut s.specs) {
        let bspec = b.specs.entry(tid).or_default();
        merge_flags(&mut bspec.flags, &sspec.flags);
        for mut t in sspec.types {
            for e in t.entries.iter_mut().flatten() {
                if let Some(&k) = key_remap.get(e.key as usize) {
                    e.key = k;
                }
            }
            match bspec.types.iter_mut().find(|bt| bt.config == t.config) {
                Some(bt) => {
                    if bt.entries.len() < t.entries.len() {
                        bt.entries.resize(t.entries.len(), None);
                    }
                    for (i, e) in t.entries.into_iter().enumerate() {
                        if bt.entries[i].is_none() && e.is_some() {
                            bt.entries[i] = e;
                        }
                    }
                }
                None => bspec.types.push(t),
            }
        }
    }
}

fn write_entry(out: &mut Vec<u8>, e: &Entry, remap: &[u32]) {
    let fix = |v: &Val| -> u32 {
        if v.t == RES_STRING {
            remap.get(v.d as usize).copied().unwrap_or(v.d)
        } else {
            v.d
        }
    };
    match &e.val {
        EntryVal::Simple(v) => {
            out.p16(8);
            out.p16(e.flags & !0x0001);
            out.p32(e.key);
            out.p16(8);
            out.push(0);
            out.push(v.t);
            out.p32(fix(v));
        }
        EntryVal::Complex { parent, maps } => {
            out.p16(16);
            out.p16(e.flags | 0x0001);
            out.p32(e.key);
            out.p32(*parent);
            out.p32(maps.len() as u32);
            for (name, v) in maps {
                out.p32(*name);
                out.p16(8);
                out.push(0);
                out.push(v.t);
                out.p32(fix(v));
            }
        }
    }
}

fn write_package(p: &Package, remap: &[u32]) -> Vec<u8> {
    let type_pool = write_pool(&p.types, &[]);
    let key_pool = write_pool(&p.keys, &[]);
    let mut body = Vec::new();
    for (&tid, spec) in &p.specs {
        let n = spec
            .types
            .iter()
            .map(|t| t.entries.len())
            .max()
            .unwrap_or(0)
            .max(spec.flags.len());
        body.p16(0x0202);
        body.p16(16);
        body.p32((16 + 4 * n) as u32);
        body.push(tid);
        body.push(0);
        body.p16(spec.types.len().min(0xffff) as u16);
        body.p32(n as u32);
        for i in 0..n {
            body.p32(spec.flags.get(i).copied().unwrap_or(0));
        }
        for t in &spec.types {
            let mut config = t.config.clone();
            while config.len() % 4 != 0 {
                config.push(0);
            }
            let hs = 20 + config.len();
            let mut offsets = Vec::with_capacity(n * 4);
            let mut data = Vec::new();
            for i in 0..n {
                match t.entries.get(i).and_then(|e| e.as_ref()) {
                    Some(e) => {
                        offsets.p32(data.len() as u32);
                        write_entry(&mut data, e, remap);
                    }
                    None => offsets.p32(0xFFFF_FFFF),
                }
            }
            let entries_start = hs + offsets.len();
            body.p16(0x0201);
            body.p16(hs as u16);
            body.p32((entries_start + data.len()) as u32);
            body.push(tid);
            body.push(0);
            body.p16(0);
            body.p32(n as u32);
            body.p32(entries_start as u32);
            body.extend(config);
            body.extend(offsets);
            body.extend(data);
        }
    }
    for o in &p.other {
        body.extend_from_slice(o);
    }
    let hs = 288usize;
    let total = hs + type_pool.len() + key_pool.len() + body.len();
    let mut out = Vec::with_capacity(total);
    out.p16(0x0200);
    out.p16(hs as u16);
    out.p32(total as u32);
    out.p32(p.id);
    let mut name = p.name.clone();
    name.resize(256, 0);
    out.extend(name);
    out.p32(hs as u32);
    out.p32(p.types.len() as u32);
    out.p32((hs + type_pool.len()) as u32);
    out.p32(p.keys.len() as u32);
    out.p32(0);
    out.extend(type_pool);
    out.extend(key_pool);
    out.extend(body);
    out
}
