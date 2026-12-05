//! APK signing: JAR (v1) + APK Signature Scheme v2, SHA-256 with RSA.
use crate::zipw::{copy_entry, is_signature_file, ZipOut};
use anyhow::{anyhow, bail, Context, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::{DecodePrivateKey, EncodePublicKey};
use rsa::signature::{SignatureEncoding, Signer};
use rsa::RsaPrivateKey;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;

pub struct Key {
    key: RsaPrivateKey,
    cert: Vec<u8>,
}

const BUILTIN_KEY: &[u8] = include_bytes!("../keys/testkey.pk8");
const BUILTIN_CERT: &[u8] = include_bytes!("../keys/testkey.x509.der");

impl Key {
    pub fn builtin() -> Result<Key> {
        Key::from_der(BUILTIN_KEY, BUILTIN_CERT.to_vec())
    }

    pub fn from_der(pk8: &[u8], cert: Vec<u8>) -> Result<Key> {
        let key = RsaPrivateKey::from_pkcs8_der(pk8).map_err(|e| anyhow!("invalid private key (need unencrypted RSA PKCS#8 .pk8): {e}"))?;
        Ok(Key { key, cert })
    }

    /// Loads a custom key: `.pk8` (PKCS#8 DER) + `.x509.pem`/`.der` certificate.
    pub fn from_files(pk8: &Path, cert: &Path) -> Result<Key> {
        let k = std::fs::read(pk8)?;
        let c = std::fs::read(cert)?;
        let c = if c.starts_with(b"-----") {
            let s = String::from_utf8_lossy(&c);
            let b: String = s.lines().filter(|l| !l.starts_with("-----")).collect();
            B64.decode(b.trim())?
        } else {
            c
        };
        Key::from_der(&k, c)
    }

    fn sign(&self, data: &[u8]) -> Vec<u8> {
        let sk = SigningKey::<Sha256>::new(self.key.clone());
        sk.sign(data).to_vec()
    }
}

// ---------- DER helpers ----------
fn der(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut v = vec![tag];
    let n = content.len();
    if n < 0x80 {
        v.push(n as u8);
    } else {
        let b = n.to_be_bytes();
        let skip = b.iter().take_while(|&&x| x == 0).count();
        v.push(0x80 | (b.len() - skip) as u8);
        v.extend_from_slice(&b[skip..]);
    }
    v.extend_from_slice(content);
    v
}

/// Returns (tag, start of content, content length, total length).
fn tlv(d: &[u8], o: usize) -> Result<(u8, usize, usize, usize)> {
    let tag = *d.get(o).ok_or_else(|| anyhow!("bad certificate"))?;
    let l0 = *d.get(o + 1).ok_or_else(|| anyhow!("bad certificate"))? as usize;
    let (len, hl) = if l0 < 0x80 {
        (l0, 2)
    } else {
        let n = l0 & 0x7f;
        let mut len = 0usize;
        for i in 0..n {
            len = (len << 8) | *d.get(o + 2 + i).ok_or_else(|| anyhow!("bad certificate"))? as usize;
        }
        (len, 2 + n)
    };
    Ok((tag, o + hl, len, hl + len))
}

/// Extracts the raw issuer Name and serial INTEGER from an X.509 certificate.
fn issuer_and_serial(cert: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    let (_, c0, _, _) = tlv(cert, 0)?; // Certificate
    let (_, mut p, _, _) = tlv(cert, c0)?; // TBSCertificate
    let (tag, _, _, total) = tlv(cert, p)?;
    if tag == 0xA0 {
        p += total; // version
    }
    let (_, _, _, st) = tlv(cert, p)?;
    let serial = cert[p..p + st].to_vec();
    p += st;
    let (_, _, _, at) = tlv(cert, p)?; // signature algorithm
    p += at;
    let (_, _, _, it) = tlv(cert, p)?;
    let issuer = cert[p..p + it].to_vec();
    Ok((issuer, serial))
}

const OID_SHA256: &[u8] = &[0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const OID_RSA: &[u8] = &[0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01];
const OID_DATA: &[u8] = &[0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x01];
const OID_SIGNED_DATA: &[u8] = &[0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x02];

fn pkcs7(key: &Key, sf: &[u8]) -> Result<Vec<u8>> {
    let (issuer, serial) = issuer_and_serial(&key.cert)?;
    let sig = key.sign(sf);
    let null = [0x05u8, 0x00];
    let alg_sha = der(0x30, &[OID_SHA256, &null].concat());
    let alg_rsa = der(0x30, &[OID_RSA, &null].concat());
    let int1 = [0x02u8, 0x01, 0x01];
    let signer_info = der(
        0x30,
        &[&int1[..], &der(0x30, &[issuer, serial].concat()), &alg_sha, &alg_rsa, &der(0x04, &sig)].concat(),
    );
    let signed_data = der(
        0x30,
        &[
            &int1[..],
            &der(0x31, &alg_sha),
            &der(0x30, OID_DATA),
            &der(0xA0, &key.cert),
            &der(0x31, &signer_info),
        ]
        .concat(),
    );
    Ok(der(0x30, &[OID_SIGNED_DATA, &der(0xA0, &signed_data)].concat()))
}

fn manifest_line(out: &mut Vec<u8>, line: &str) {
    let b = line.as_bytes();
    if b.len() <= 70 {
        out.extend_from_slice(b);
        out.extend_from_slice(b"\r\n");
        return;
    }
    out.extend_from_slice(&b[..70]);
    out.extend_from_slice(b"\r\n");
    for chunk in b[70..].chunks(69) {
        out.push(b' ');
        out.extend_from_slice(chunk);
        out.extend_from_slice(b"\r\n");
    }
}

// ---------- v2 ----------
const CHUNK: usize = 1 << 20;

fn lp(data: &[u8]) -> Vec<u8> {
    let mut v = (data.len() as u32).to_le_bytes().to_vec();
    v.extend_from_slice(data);
    v
}

fn digest_sections(f: &mut File, sections: &[(u64, u64)], eocd: &[u8]) -> Result<Vec<u8>> {
    let mut chunk_digests: Vec<u8> = Vec::new();
    let mut count = 0u32;
    let mut buf = vec![0u8; CHUNK];
    let mut add = |data: &[u8], cd: &mut Vec<u8>| {
        let mut h = Sha256::new();
        h.update([0xa5u8]);
        h.update((data.len() as u32).to_le_bytes());
        h.update(data);
        cd.extend_from_slice(&h.finalize());
    };
    for &(start, len) in sections {
        f.seek(SeekFrom::Start(start))?;
        let mut left = len;
        while left > 0 {
            let n = left.min(CHUNK as u64) as usize;
            f.read_exact(&mut buf[..n])?;
            add(&buf[..n], &mut chunk_digests);
            count += 1;
            left -= n as u64;
        }
    }
    for c in eocd.chunks(CHUNK) {
        add(c, &mut chunk_digests);
        count += 1;
    }
    let mut h = Sha256::new();
    h.update([0x5au8]);
    h.update(count.to_le_bytes());
    h.update(&chunk_digests);
    Ok(h.finalize().to_vec())
}

fn find_eocd(f: &mut File) -> Result<(u64, Vec<u8>)> {
    let len = f.metadata()?.len();
    let tail = len.min(66_000);
    f.seek(SeekFrom::Start(len - tail))?;
    let mut buf = vec![0u8; tail as usize];
    f.read_exact(&mut buf)?;
    for i in (0..buf.len().saturating_sub(21)).rev() {
        if buf[i..i + 4] == [0x50, 0x4b, 0x05, 0x06] {
            return Ok((len - tail + i as u64, buf[i..].to_vec()));
        }
    }
    bail!("not a valid zip file (no end of central directory)")
}

fn sign_v2(path: &Path, out: &Path, key: &Key) -> Result<()> {
    let mut f = File::open(path)?;
    let (eocd_off, eocd) = find_eocd(&mut f)?;
    let cd_off = u32::from_le_bytes(eocd[16..20].try_into()?) as u64;
    let digest = digest_sections(&mut f, &[(0, cd_off), (cd_off, eocd_off - cd_off)], &eocd)?;
    const ALG: u32 = 0x0103; // RSASSA-PKCS1-v1_5 with SHA2-256
    let mut d = ALG.to_le_bytes().to_vec();
    d.extend(lp(&digest));
    let digests = lp(&lp(&d));
    let certs = lp(&lp(&key.cert));
    let signed_data = [digests, certs, lp(&[])].concat();
    let sig = key.sign(&signed_data);
    let mut s = ALG.to_le_bytes().to_vec();
    s.extend(lp(&sig));
    let signatures = lp(&lp(&s));
    let pubkey = key.key.to_public_key().to_public_key_der().map_err(|e| anyhow!("{e}"))?;
    let signer = [lp(&signed_data), signatures, lp(pubkey.as_bytes())].concat();
    let value = lp(&lp(&signer));
    let mut pair = Vec::new();
    pair.extend(((value.len() + 4) as u64).to_le_bytes());
    pair.extend(0x7109_871au32.to_le_bytes());
    pair.extend(&value);
    let size = (pair.len() + 8 + 16) as u64;
    let mut block = size.to_le_bytes().to_vec();
    block.extend(&pair);
    block.extend(size.to_le_bytes());
    block.extend(b"APK Sig Block 42");

    let mut o = std::io::BufWriter::with_capacity(1 << 20, File::create(out)?);
    f.seek(SeekFrom::Start(0))?;
    std::io::copy(&mut (&mut f).take(cd_off), &mut o)?;
    o.write_all(&block)?;
    std::io::copy(&mut (&mut f).take(eocd_off - cd_off), &mut o)?;
    let mut e = eocd.clone();
    e[16..20].copy_from_slice(&((cd_off + block.len() as u64) as u32).to_le_bytes());
    o.write_all(&e)?;
    o.flush()?;
    Ok(())
}

/// Re-packs `input` (dropping old signatures, aligning entries) and signs it with v1 + v2.
pub fn sign_apk(input: &Path, output: &Path, key: &Key, log: &dyn Fn(String)) -> Result<()> {
    let tmp = output.with_extension("unsigned.tmp");
    {
        let mut ar = zip::ZipArchive::new(BufReader::new(File::open(input).context("open APK")?))?;
        let mut out = ZipOut::create(&tmp, 6)?;
        let mut mf = Vec::new();
        mf.extend_from_slice(b"Manifest-Version: 1.0\r\nBuilt-By: AntiSplit for Windows\r\nCreated-By: AntiSplit for Windows\r\n\r\n");
        let mut sections: Vec<(String, Vec<u8>)> = vec![];
        let mut names: Vec<(usize, String)> = (0..ar.len())
            .filter_map(|i| {
                let f = ar.by_index_raw(i).ok()?;
                let n = f.name().to_string();
                if f.is_dir() || is_signature_file(&n) { None } else { Some((i, n)) }
            })
            .collect();
        // AndroidManifest.xml first is conventional
        names.sort_by_key(|(_, n)| if n == "AndroidManifest.xml" { 0 } else { 1 });
        for (i, name) in &names {
            if out.contains(name) {
                continue;
            }
            let mut h = Sha256::new();
            h.update(crate::zipw::read_entry(&mut ar, *i)?);
            copy_entry(&mut out, &mut ar, *i, name)?;
            let mut sec = Vec::new();
            manifest_line(&mut sec, &format!("Name: {name}"));
            manifest_line(&mut sec, &format!("SHA-256-Digest: {}", B64.encode(h.finalize())));
            sec.extend_from_slice(b"\r\n");
            mf.extend_from_slice(&sec);
            sections.push((name.clone(), sec));
        }
        let mut sf = Vec::new();
        sf.extend_from_slice(b"Signature-Version: 1.0\r\nCreated-By: 1.0 (Android)\r\n");
        sf.extend_from_slice(format!("SHA-256-Digest-Manifest: {}\r\n", B64.encode(Sha256::digest(&mf))).as_bytes());
        sf.extend_from_slice(b"X-Android-APK-Signed: 2\r\n\r\n");
        for (name, sec) in &sections {
            manifest_line(&mut sf, &format!("Name: {name}"));
            manifest_line(&mut sf, &format!("SHA-256-Digest: {}", B64.encode(Sha256::digest(sec))));
            sf.extend_from_slice(b"\r\n");
        }
        let rsa = pkcs7(key, &sf)?;
        out.add_bytes("META-INF/MANIFEST.MF", &mf, true)?;
        out.add_bytes("META-INF/CERT.SF", &sf, true)?;
        out.add_bytes("META-INF/CERT.RSA", &rsa, true)?;
        out.finish()?;
        log(format!("Signed (v1) {} entries", sections.len()));
    }
    let r = sign_v2(&tmp, output, key);
    let _ = std::fs::remove_file(&tmp);
    r?;
    log("Signed (v2) with APK Signature Scheme v2".into());
    Ok(())
}

pub fn cert_sha256(key: &Key) -> String {
    Sha256::digest(&key.cert).iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}
