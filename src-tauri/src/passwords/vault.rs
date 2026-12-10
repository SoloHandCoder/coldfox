//! Password encryption with Windows DPAPI: only the signed-in Windows user on
//! this PC can decrypt. Nothing readable is ever written to disk.

use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

/// Marks Coldfox's blobs so another app's DPAPI data can't be passed off as ours.
const ENTROPY: &[u8] = b"coldfox-passwords-v1";

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
}

unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
    }
    v
}

pub fn protect(plain: &str) -> Option<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let entropy = blob(ENTROPY);
    unsafe {
        CryptProtectData(&blob(plain.as_bytes()), None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            .ok()?;
        Some(take(out))
    }
}

pub fn unprotect(data: &[u8]) -> Option<String> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let entropy = blob(ENTROPY);
    unsafe {
        CryptUnprotectData(&blob(data), None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        String::from_utf8(take(out)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_is_not_plaintext() {
        let blob = protect("hunter2-ünïcode").unwrap();
        assert!(!blob.windows(7).any(|w| w == b"hunter2"));
        assert_eq!(unprotect(&blob).unwrap(), "hunter2-ünïcode");
    }

    #[test]
    fn garbage_does_not_decrypt() {
        assert_eq!(unprotect(b"not a dpapi blob"), None);
    }
}
