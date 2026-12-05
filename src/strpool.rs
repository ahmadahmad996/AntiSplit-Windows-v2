//! Android binary string pool (ResStringPool) reader and writer.
use crate::bin::*;
use anyhow::{bail, Result};

const FLAG_UTF8: u32 = 0x100;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    pub name: String,
    pub first: u32,
    pub last: u32,
}

#[derive(Default, Clone, Debug)]
pub struct StringPool {
    pub strings: Vec<String>,
    /// styles[i] belongs to strings[i]; shorter than `strings` when only some strings are styled.
    pub styles: Vec<Vec<Span>>,
}

fn utf8_len(d: &[u8], o: &mut usize) -> Result<usize> {
    let b0 = *d.get(*o).ok_or_else(|| anyhow::anyhow!("bad string"))? as usize;
    *o += 1;
    if b0 & 0x80 != 0 {
        let b1 = *d.get(*o).ok_or_else(|| anyhow::anyhow!("bad string"))? as usize;
        *o += 1;
        Ok(((b0 & 0x7f) << 8) | b1)
    } else {
        Ok(b0)
    }
}

fn utf16_len(d: &[u8], o: &mut usize) -> Result<usize> {
    let a = u16_at(d, *o)? as usize;
    *o += 2;
    if a & 0x8000 != 0 {
        let b = u16_at(d, *o)? as usize;
        *o += 2;
        Ok(((a & 0x7fff) << 16) | b)
    } else {
        Ok(a)
    }
}

impl StringPool {
    /// `d` is the whole chunk starting at its header.
    pub fn parse(d: &[u8]) -> Result<StringPool> {
        if u16_at(d, 0)? != 0x0001 {
            bail!("not a string pool");
        }
        let hs = u16_at(d, 2)? as usize;
        let size = (u32_at(d, 4)? as usize).min(d.len());
        let d = &d[..size];
        let count = u32_at(d, 8)? as usize;
        let style_count = u32_at(d, 12)? as usize;
        let flags = u32_at(d, 16)?;
        let strings_start = u32_at(d, 20)? as usize;
        let styles_start = u32_at(d, 24)? as usize;
        let utf8 = flags & FLAG_UTF8 != 0;
        let mut strings = Vec::with_capacity(count);
        for i in 0..count {
            let off = u32_at(d, hs + i * 4)? as usize;
            let mut o = strings_start + off;
            let s = if utf8 {
                let _chars = utf8_len(d, &mut o)?;
                let bytes = utf8_len(d, &mut o)?;
                let raw = slice(d, o, bytes).unwrap_or(&[]);
                String::from_utf8_lossy(raw).into_owned()
            } else {
                let chars = utf16_len(d, &mut o)?;
                let mut v = Vec::with_capacity(chars);
                for k in 0..chars {
                    match u16_at(d, o + k * 2) {
                        Ok(c) => v.push(c),
                        Err(_) => break,
                    }
                }
                String::from_utf16_lossy(&v)
            };
            strings.push(s);
        }
        let mut raw_styles: Vec<Vec<(u32, u32, u32)>> = Vec::with_capacity(style_count);
        for i in 0..style_count {
            let off = u32_at(d, hs + count * 4 + i * 4)? as usize;
            let mut o = styles_start + off;
            let mut spans = vec![];
            loop {
                let name = u32_at(d, o)?;
                if name == 0xFFFF_FFFF {
                    break;
                }
                spans.push((name, u32_at(d, o + 4)?, u32_at(d, o + 8)?));
                o += 12;
            }
            raw_styles.push(spans);
        }
        let styles = raw_styles
            .into_iter()
            .map(|v| {
                v.into_iter()
                    .map(|(n, f, l)| Span {
                        name: strings.get(n as usize).cloned().unwrap_or_default(),
                        first: f,
                        last: l,
                    })
                    .collect()
            })
            .collect();
        Ok(StringPool { strings, styles })
    }

    pub fn get(&self, i: u32) -> Option<&str> {
        self.strings.get(i as usize).map(|s| s.as_str())
    }
}

/// Writes a string pool. `styles[i]` (index triples) belongs to `strings[i]`.
pub fn write_pool(strings: &[String], styles: &[Vec<(u32, u32, u32)>]) -> Vec<u8> {
    let too_long = strings
        .iter()
        .any(|s| s.len() > 0x7fff || s.encode_utf16().count() > 0x7fff);
    let utf8 = !too_long;
    let mut data: Vec<u8> = Vec::new();
    let mut offsets = Vec::with_capacity(strings.len());
    for s in strings {
        offsets.push(data.len() as u32);
        if utf8 {
            let u16len = s.encode_utf16().count();
            for v in [u16len, s.len()] {
                if v > 0x7f {
                    data.push(0x80 | (v >> 8) as u8);
                    data.push(v as u8);
                } else {
                    data.push(v as u8);
                }
            }
            data.extend_from_slice(s.as_bytes());
            data.push(0);
        } else {
            let u: Vec<u16> = s.encode_utf16().collect();
            let n = u.len();
            if n > 0x7fff {
                data.p16(0x8000 | (n >> 16) as u16);
                data.p16(n as u16);
            } else {
                data.p16(n as u16);
            }
            for c in u {
                data.p16(c);
            }
            data.p16(0);
        }
    }
    while data.len() % 4 != 0 {
        data.push(0);
    }
    let mut sdata: Vec<u8> = Vec::new();
    let mut soffsets = Vec::with_capacity(styles.len());
    for spans in styles {
        soffsets.push(sdata.len() as u32);
        for &(n, f, l) in spans {
            sdata.p32(n);
            sdata.p32(f);
            sdata.p32(l);
        }
        sdata.p32(0xFFFF_FFFF);
    }
    if !styles.is_empty() {
        sdata.p32(0xFFFF_FFFF);
        sdata.p32(0xFFFF_FFFF);
    }
    let hs = 28usize;
    let strings_start = hs + 4 * strings.len() + 4 * styles.len();
    let styles_start = if styles.is_empty() { 0 } else { strings_start + data.len() };
    let total = strings_start + data.len() + sdata.len();
    let mut out = Vec::with_capacity(total);
    out.p16(0x0001);
    out.p16(hs as u16);
    out.p32(total as u32);
    out.p32(strings.len() as u32);
    out.p32(styles.len() as u32);
    out.p32(if utf8 { FLAG_UTF8 } else { 0 });
    out.p32(strings_start as u32);
    out.p32(styles_start as u32);
    for o in offsets {
        out.p32(o);
    }
    for o in soffsets {
        out.p32(o);
    }
    out.extend_from_slice(&data);
    out.extend_from_slice(&sdata);
    out
}
