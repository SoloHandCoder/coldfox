//! Decrypts Firefox saved logins (key4.db + logins.json) on this PC, the way
//! Firefox's own NSS library does. Supports current profiles (PBES2 with
//! AES-256) and older ones (SHA-1 + 3DES).

use aes::Aes256;
use cbc::cipher::{block_padding::NoPadding, BlockDecryptMut, KeyIvInit};
use hmac::{Hmac, Mac};
use sha1::{Digest, Sha1};
use std::path::Path;

const OID_PBES2: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0d];
const OID_PBE_SHA1_3DES: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x0c, 0x05, 0x01, 0x03];
const OID_DES_EDE3_CBC: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x03, 0x07];
const OID_AES256_CBC: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x01, 0x2a];

#[derive(Debug, PartialEq)]
pub enum NssError {
    /// The profile has a primary password and the one given is wrong/missing.
    NeedPassword,
    Unsupported(&'static str),
    Corrupt,
}

// ---------- minimal DER reader ----------

/// One TLV: (tag, value, rest).
fn tlv(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = input.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (len, rest) = if first < 0x80 {
        (first as usize, rest)
    } else {
        let n = (first & 0x7f) as usize;
        if n == 0 || n > 4 || rest.len() < n {
            return None;
        }
        (rest[..n].iter().fold(0usize, |a, &b| (a << 8) | b as usize), &rest[n..])
    };
    if rest.len() < len {
        return None;
    }
    Some((tag, &rest[..len], &rest[len..]))
}

/// The children of a SEQUENCE (or the whole input), as (tag, value) pairs.
fn items(mut input: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let mut out = Vec::new();
    while !input.is_empty() {
        let (t, v, rest) = tlv(input)?;
        out.push((t, v));
        input = rest;
    }
    Some(out)
}

fn seq(v: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    items(v)
}

fn int(v: &[u8]) -> u32 {
    v.iter().fold(0u32, |a, &b| (a << 8) | b as u32)
}

fn unpad(mut v: Vec<u8>) -> Option<Vec<u8>> {
    let n = *v.last()? as usize;
    if n == 0 || n > 16 || n > v.len() || !v[v.len() - n..].iter().all(|&b| b as usize == n) {
        return None;
    }
    v.truncate(v.len() - n);
    Some(v)
}

fn aes_cbc(key: &[u8], iv: &[u8], ct: &[u8]) -> Option<Vec<u8>> {
    let mut buf = ct.to_vec();
    let n = cbc::Decryptor::<Aes256>::new_from_slices(key, iv).ok()?.decrypt_padded_mut::<NoPadding>(&mut buf).ok()?.len();
    buf.truncate(n);
    Some(buf)
}

fn des3_cbc(key: &[u8], iv: &[u8], ct: &[u8]) -> Option<Vec<u8>> {
    let mut buf = ct.to_vec();
    let n = cbc::Decryptor::<des::TdesEde3>::new_from_slices(key, iv).ok()?.decrypt_padded_mut::<NoPadding>(&mut buf).ok()?.len();
    buf.truncate(n);
    Some(buf)
}

fn hmac_sha1(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut m = <Hmac<Sha1> as Mac>::new_from_slice(key).expect("any key length");
    m.update(data);
    m.finalize().into_bytes().to_vec()
}

/// Decrypts a key4.db item (password-check or the master key) encrypted
/// with the global salt and the primary password ("" if none).
pub fn decrypt_pbe(item: &[u8], global_salt: &[u8], password: &str) -> Result<Vec<u8>, NssError> {
    let outer = tlv(item).and_then(|(_, v, _)| seq(v)).ok_or(NssError::Corrupt)?;
    let [(_, algo), (_, ct)] = outer.as_slice() else { return Err(NssError::Corrupt) };
    let algo = seq(algo).ok_or(NssError::Corrupt)?;
    let (oid, params) = (algo.first().ok_or(NssError::Corrupt)?.1, algo.get(1).ok_or(NssError::Corrupt)?.1);
    let mut hp = Sha1::new();
    hp.update(global_salt);
    hp.update(password.as_bytes());
    let hp = hp.finalize().to_vec();

    let plain = if oid == OID_PBES2 {
        let p = seq(params).ok_or(NssError::Corrupt)?;
        let kdf = seq(p.first().ok_or(NssError::Corrupt)?.1).ok_or(NssError::Corrupt)?;
        let kdf_params = seq(kdf.get(1).ok_or(NssError::Corrupt)?.1).ok_or(NssError::Corrupt)?;
        let salt = kdf_params.first().ok_or(NssError::Corrupt)?.1;
        let iter = int(kdf_params.get(1).ok_or(NssError::Corrupt)?.1);
        let key_len = kdf_params.get(2).map(|k| int(k.1) as usize).unwrap_or(32);
        if key_len != 32 || iter == 0 || iter > 10_000_000 {
            return Err(NssError::Unsupported("key size"));
        }
        let cipher = seq(p.get(1).ok_or(NssError::Corrupt)?.1).ok_or(NssError::Corrupt)?;
        if cipher.first().map(|c| c.1) != Some(OID_AES256_CBC) {
            return Err(NssError::Unsupported("cipher"));
        }
        let iv_raw = cipher.get(1).ok_or(NssError::Corrupt)?.1;
        // NSS keeps the IV's DER header (04 0e) as the first two IV bytes.
        let mut iv = vec![0x04, iv_raw.len() as u8];
        iv.extend_from_slice(iv_raw);
        if iv.len() != 16 {
            return Err(NssError::Corrupt);
        }
        let mut key = [0u8; 32];
        pbkdf2::pbkdf2_hmac::<sha2::Sha256>(&hp, salt, iter, &mut key);
        aes_cbc(&key, &iv, ct).ok_or(NssError::NeedPassword)?
    } else if oid == OID_PBE_SHA1_3DES {
        let p = seq(params).ok_or(NssError::Corrupt)?;
        let entry_salt = p.first().ok_or(NssError::Corrupt)?.1;
        let mut pes = entry_salt.to_vec();
        pes.resize(pes.len().max(20), 0);
        let chp = {
            let mut h = Sha1::new();
            h.update(&hp);
            h.update(entry_salt);
            h.finalize().to_vec()
        };
        let k1 = hmac_sha1(&chp, &[pes.as_slice(), entry_salt].concat());
        let tk = hmac_sha1(&chp, &pes);
        let k2 = hmac_sha1(&chp, &[tk.as_slice(), entry_salt].concat());
        let k = [k1, k2].concat();
        des3_cbc(&k[..24], &k[k.len() - 8..], ct).ok_or(NssError::NeedPassword)?
    } else {
        return Err(NssError::Unsupported("key protection"));
    };
    unpad(plain).ok_or(NssError::NeedPassword)
}

/// Decrypts one logins.json field with the profile's master key.
pub fn decrypt_field(b64: &str, master_key: &[u8]) -> Option<String> {
    use base64::Engine;
    let raw = base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()?;
    let (_, body, _) = tlv(&raw)?;
    let parts = seq(body)?;
    let [_, (_, algo), (_, ct)] = parts.as_slice() else { return None };
    let algo = seq(algo)?;
    let (oid, iv) = (algo.first()?.1, algo.get(1)?.1);
    let plain = if oid == OID_DES_EDE3_CBC {
        des3_cbc(master_key.get(..24)?, iv, ct)?
    } else if oid == OID_AES256_CBC {
        aes_cbc(master_key.get(..32)?, iv, ct)?
    } else {
        return None;
    };
    String::from_utf8(unpad(plain)?).ok()
}

/// Reads the master key from a profile's key4.db, checking the primary password.
pub fn master_key(key4: &Path, password: &str) -> Result<Vec<u8>, NssError> {
    let conn = rusqlite::Connection::open_with_flags(key4, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| NssError::Corrupt)?;
    let (salt, check): (Vec<u8>, Vec<u8>) = conn
        .query_row("SELECT item1, item2 FROM metaData WHERE id = 'password'", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|_| NssError::Corrupt)?;
    if decrypt_pbe(&check, &salt, password)? != b"password-check" {
        return Err(NssError::NeedPassword);
    }
    let mut st = conn.prepare("SELECT a11 FROM nssPrivate").map_err(|_| NssError::Corrupt)?;
    let rows: Vec<Vec<u8>> =
        st.query_map([], |r| r.get(0)).map_err(|_| NssError::Corrupt)?.filter_map(Result::ok).collect();
    rows.iter().find_map(|a11| decrypt_pbe(a11, &salt, password).ok().filter(|k| k.len() >= 24)).ok_or(NssError::Corrupt)
}

#[cfg(test)]
pub mod testing {
    //! Builds key4.db / logins.json data the way Firefox does, for tests.
    use super::*;
    use cbc::cipher::{block_padding::Pkcs7, BlockEncryptMut};

    pub fn der(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        let n = content.len();
        if n < 0x80 {
            out.push(n as u8);
        } else if n < 0x100 {
            out.extend([0x81, n as u8]);
        } else {
            out.extend([0x82, (n >> 8) as u8, n as u8]);
        }
        out.extend_from_slice(content);
        out
    }
    fn s(parts: &[Vec<u8>]) -> Vec<u8> {
        der(0x30, &parts.concat())
    }

    /// An item encrypted like current Firefox (PBES2 / PBKDF2-SHA256 / AES-256-CBC).
    pub fn pbes2(plain: &[u8], global_salt: &[u8], password: &str) -> Vec<u8> {
        let (salt, iv14, iter) = ([7u8; 32], [9u8; 14], 1000u32);
        let mut h = Sha1::new();
        h.update(global_salt);
        h.update(password.as_bytes());
        let hp = h.finalize();
        let mut key = [0u8; 32];
        pbkdf2::pbkdf2_hmac::<sha2::Sha256>(&hp, &salt, iter, &mut key);
        let mut iv = vec![0x04, 0x0e];
        iv.extend_from_slice(&iv14);
        let ct = cbc::Encryptor::<Aes256>::new_from_slices(&key, &iv).unwrap().encrypt_padded_vec_mut::<Pkcs7>(plain);
        s(&[
            s(&[
                der(0x06, OID_PBES2),
                s(&[
                    s(&[
                        der(0x06, &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x05, 0x0c]),
                        s(&[der(0x04, &salt), der(0x02, &iter.to_be_bytes()[2..]), der(0x02, &[32])]),
                    ]),
                    s(&[der(0x06, OID_AES256_CBC), der(0x04, &iv14)]),
                ]),
            ]),
            der(0x04, &ct),
        ])
    }

    /// A logins.json field encrypted with AES-256-CBC under `key`, base64.
    pub fn field(plain: &str, key: &[u8]) -> String {
        use base64::Engine;
        let iv = [3u8; 16];
        let ct = cbc::Encryptor::<Aes256>::new_from_slices(&key[..32], &iv)
            .unwrap()
            .encrypt_padded_vec_mut::<Pkcs7>(plain.as_bytes());
        let blob = s(&[der(0x04, &[0xf8; 16]), s(&[der(0x06, OID_AES256_CBC), der(0x04, &iv)]), der(0x04, &ct)]);
        base64::engine::general_purpose::STANDARD.encode(blob)
    }

    /// Writes a key4.db for `password` holding `master`.
    pub fn key4(path: &Path, password: &str, master: &[u8]) {
        let salt = b"global-salt-0123456789";
        let conn = rusqlite::Connection::open(path).unwrap();
        conn.execute_batch("CREATE TABLE metaData (id TEXT PRIMARY KEY, item1, item2); CREATE TABLE nssPrivate (a11, a102);")
            .unwrap();
        conn.execute(
            "INSERT INTO metaData VALUES ('password', ?1, ?2)",
            rusqlite::params![salt.to_vec(), pbes2(b"password-check", salt, password)],
        )
        .unwrap();
        conn.execute("INSERT INTO nssPrivate VALUES (?1, x'f8')", [pbes2(master, salt, password)]).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn decrypts_current_profiles() {
        let dir = tempfile::tempdir().unwrap();
        let master = [5u8; 32];
        key4(&dir.path().join("key4.db"), "", &master);
        let key = master_key(&dir.path().join("key4.db"), "").unwrap();
        assert_eq!(key, master);
        assert_eq!(decrypt_field(&field("ann@example.com", &key), &key).as_deref(), Some("ann@example.com"));
    }

    #[test]
    fn primary_password_is_checked() {
        let dir = tempfile::tempdir().unwrap();
        key4(&dir.path().join("key4.db"), "s3cret", &[6u8; 32]);
        assert_eq!(master_key(&dir.path().join("key4.db"), ""), Err(NssError::NeedPassword));
        assert_eq!(master_key(&dir.path().join("key4.db"), "s3cret").unwrap(), [6u8; 32]);
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(decrypt_field("bm90IGRlcg==", &[1u8; 32]), None);
        assert!(decrypt_pbe(b"\x30\x01", b"", "").is_err());
    }
}
