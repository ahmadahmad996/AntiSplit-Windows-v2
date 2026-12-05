//! Little-endian binary helpers with bounds checking.
use anyhow::{bail, Result};

pub fn u16_at(d: &[u8], o: usize) -> Result<u16> {
    if o + 2 > d.len() {
        bail!("unexpected end of data at {o}");
    }
    Ok(u16::from_le_bytes([d[o], d[o + 1]]))
}

pub fn u32_at(d: &[u8], o: usize) -> Result<u32> {
    if o + 4 > d.len() {
        bail!("unexpected end of data at {o}");
    }
    Ok(u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]))
}

pub fn slice(d: &[u8], start: usize, len: usize) -> Result<&[u8]> {
    if start.checked_add(len).map_or(true, |e| e > d.len()) {
        bail!("chunk out of bounds ({start}+{len} > {})", d.len());
    }
    Ok(&d[start..start + len])
}

pub trait Put {
    fn p16(&mut self, v: u16);
    fn p32(&mut self, v: u32);
    fn p64(&mut self, v: u64);
    fn set32(&mut self, at: usize, v: u32);
}

impl Put for Vec<u8> {
    fn p16(&mut self, v: u16) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    fn p32(&mut self, v: u32) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    fn p64(&mut self, v: u64) {
        self.extend_from_slice(&v.to_le_bytes());
    }
    fn set32(&mut self, at: usize, v: u32) {
        self[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
}
