//! Minimal ZIP writer with zipalign-compatible alignment of stored entries.
use anyhow::{bail, Result};
use flate2::{write::DeflateEncoder, Compression};
use std::fs::File;
use std::io::{BufWriter, Read, Seek, Write};
use std::path::Path;

struct Cd {
    name: Vec<u8>,
    method: u16,
    crc: u32,
    csize: u32,
    usize: u32,
    offset: u32,
    extra_len: u16,
}

pub struct ZipOut {
    w: BufWriter<File>,
    pos: u64,
    cd: Vec<Cd>,
    pub level: u32,
}

pub fn alignment_for(name: &str) -> u64 {
    if name.ends_with(".so") { 4096 } else { 4 }
}

impl ZipOut {
    pub fn create(path: &Path, level: u32) -> Result<ZipOut> {
        Ok(ZipOut { w: BufWriter::with_capacity(1 << 20, File::create(path)?), pos: 0, cd: vec![], level })
    }

    fn header(&mut self, name: &str, method: u16, crc: u32, csize: u64, usize: u64) -> Result<()> {
        if csize > u32::MAX as u64 || usize > u32::MAX as u64 || self.pos > u32::MAX as u64 {
            bail!("APK larger than 4 GB is not supported");
        }
        let nb = name.as_bytes();
        let mut extra_len = 0usize;
        if method == 0 {
            let align = alignment_for(name);
            let data_off = self.pos + 30 + nb.len() as u64;
            let mut pad = (align - (data_off + 6) % align) % align;
            if pad > 0xffff { pad = 0; }
            extra_len = 6 + pad as usize;
        }
        let mut h = Vec::with_capacity(30 + nb.len() + extra_len);
        h.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        h.extend_from_slice(&20u16.to_le_bytes());
        h.extend_from_slice(&0x0800u16.to_le_bytes());
        h.extend_from_slice(&method.to_le_bytes());
        h.extend_from_slice(&0x0021u16.to_le_bytes()); // time 00:01:02
        h.extend_from_slice(&0x0021u16.to_le_bytes()); // date 1980-01-01
        h.extend_from_slice(&crc.to_le_bytes());
        h.extend_from_slice(&(csize as u32).to_le_bytes());
        h.extend_from_slice(&(usize as u32).to_le_bytes());
        h.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        h.extend_from_slice(&(extra_len as u16).to_le_bytes());
        h.extend_from_slice(nb);
        if extra_len > 0 {
            h.extend_from_slice(&0xd935u16.to_le_bytes());
            h.extend_from_slice(&((extra_len - 4) as u16).to_le_bytes());
            h.extend_from_slice(&(alignment_for(name) as u16).to_le_bytes());
            h.resize(h.len() + extra_len - 6, 0);
        }
        self.cd.push(Cd {
            name: nb.to_vec(),
            method,
            crc,
            csize: csize as u32,
            usize: usize as u32,
            offset: self.pos as u32,
            extra_len: 0,
        });
        self.w.write_all(&h)?;
        self.pos += h.len() as u64;
        Ok(())
    }

    /// Copies already-compressed data as is.
    pub fn add_raw(&mut self, name: &str, method: u16, crc: u32, csize: u64, usize: u64, r: &mut dyn Read) -> Result<()> {
        self.header(name, method, crc, csize, usize)?;
        let n = std::io::copy(&mut r.take(csize), &mut self.w)?;
        if n != csize {
            bail!("truncated entry {name}");
        }
        self.pos += n;
        Ok(())
    }

    pub fn add_bytes(&mut self, name: &str, data: &[u8], compress: bool) -> Result<()> {
        let crc = crc32fast::hash(data);
        if compress {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::new(self.level));
            enc.write_all(data)?;
            let c = enc.finish()?;
            if c.len() < data.len() {
                return self.add_raw(name, 8, crc, c.len() as u64, data.len() as u64, &mut c.as_slice());
            }
        }
        self.add_raw(name, 0, crc, data.len() as u64, data.len() as u64, &mut &data[..])
    }

    pub fn contains(&self, name: &str) -> bool {
        self.cd.iter().any(|c| c.name == name.as_bytes())
    }

    pub fn finish(mut self) -> Result<()> {
        let cd_start = self.pos;
        let mut buf = Vec::new();
        for c in &self.cd {
            buf.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            buf.extend_from_slice(&20u16.to_le_bytes());
            buf.extend_from_slice(&20u16.to_le_bytes());
            buf.extend_from_slice(&0x0800u16.to_le_bytes());
            buf.extend_from_slice(&c.method.to_le_bytes());
            buf.extend_from_slice(&0x0021u16.to_le_bytes());
            buf.extend_from_slice(&0x0021u16.to_le_bytes());
            buf.extend_from_slice(&c.crc.to_le_bytes());
            buf.extend_from_slice(&c.csize.to_le_bytes());
            buf.extend_from_slice(&c.usize.to_le_bytes());
            buf.extend_from_slice(&(c.name.len() as u16).to_le_bytes());
            buf.extend_from_slice(&c.extra_len.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&0u32.to_le_bytes());
            buf.extend_from_slice(&c.offset.to_le_bytes());
            buf.extend_from_slice(&c.name);
        }
        if self.cd.len() > 0xffff {
            bail!("too many files in APK (more than 65535)");
        }
        let n = self.cd.len() as u16;
        let cd_len = buf.len() as u32;
        buf.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&n.to_le_bytes());
        buf.extend_from_slice(&n.to_le_bytes());
        buf.extend_from_slice(&cd_len.to_le_bytes());
        buf.extend_from_slice(&(cd_start as u32).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        self.w.write_all(&buf)?;
        self.w.flush()?;
        Ok(())
    }
}

/// Reads the raw (still compressed) bytes and the method of an entry without any checksum check.
fn raw_entry<R: Read + Seek>(ar: &mut zip::ZipArchive<R>, idx: usize) -> Result<(u16, Vec<u8>, u64)> {
    let mut f = ar.by_index_raw(idx)?;
    let (cs, us) = (f.compressed_size(), f.size());
    let mut method = match f.compression() {
        zip::CompressionMethod::Stored => 0u16,
        zip::CompressionMethod::Deflated => 8u16,
        // protected APKs often write a fake method: Android treats anything else as stored
        _ => 0u16,
    };
    let mut raw = Vec::with_capacity(cs as usize);
    (&mut f).take(cs).read_to_end(&mut raw)?;
    if method == 8 && cs == us && inflate(&raw).is_err() {
        method = 0;
    }
    Ok((method, raw, us))
}

fn inflate(raw: &[u8]) -> Result<Vec<u8>> {
    let mut v = Vec::new();
    flate2::read::DeflateDecoder::new(raw).read_to_end(&mut v)?;
    Ok(v)
}

/// Reads an entry's content, ignoring wrong CRC values ("invalid checksum") and fake headers.
pub fn read_entry<R: Read + Seek>(ar: &mut zip::ZipArchive<R>, idx: usize) -> Result<Vec<u8>> {
    let (method, raw, _) = raw_entry(ar, idx)?;
    if method == 8 { inflate(&raw) } else { Ok(raw) }
}

/// Same as `read_entry`, by file name.
pub fn read_named<R: Read + Seek>(ar: &mut zip::ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
    let idx = ar.index_for_name(name)?;
    read_entry(ar, idx).ok()
}

/// Copies one entry of a source archive into the output, keeping its compressed bytes.
/// The CRC is recomputed, so entries with a wrong checksum are repaired.
pub fn copy_entry<R: Read + Seek>(out: &mut ZipOut, ar: &mut zip::ZipArchive<R>, idx: usize, name: &str) -> Result<()> {
    let (method, raw, _) = raw_entry(ar, idx)?;
    if method == 8 {
        let data = inflate(&raw).map_err(|e| anyhow::anyhow!("{name}: {e}"))?;
        let crc = crc32fast::hash(&data);
        out.add_raw(name, 8, crc, raw.len() as u64, data.len() as u64, &mut raw.as_slice())
    } else {
        let crc = crc32fast::hash(&raw);
        out.add_raw(name, 0, crc, raw.len() as u64, raw.len() as u64, &mut raw.as_slice())
    }
}

/// True for v1 signature files and other per-signature metadata that must not be copied.
pub fn is_signature_file(name: &str) -> bool {
    let u = name.to_ascii_uppercase();
    if u == "STAMP-CERT-SHA256" {
        return true;
    }
    if let Some(rest) = u.strip_prefix("META-INF/") {
        if rest.contains('/') {
            return false;
        }
        return rest == "MANIFEST.MF"
            || rest.ends_with(".SF")
            || rest.ends_with(".RSA")
            || rest.ends_with(".DSA")
            || rest.ends_with(".EC");
    }
    false
}
