#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};

fn key_file_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("Intip").join("ai.key")
}

/// Encrypts arbitrary UTF-8 secret bytes using Windows user DPAPI (`CryptProtectData`).
pub fn dpapi_protect(plain: &str) -> Option<Vec<u8>> {
    if plain.is_empty() {
        return Some(Vec::new());
    }
    let bytes = plain.as_bytes();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    let desc: Vec<u16> = "Intip AI Key\0".encode_utf16().collect();
    unsafe {
        if CryptProtectData(
            &in_blob,
            PCWSTR(desc.as_ptr()),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_err()
        {
            return None;
        }
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let encrypted = slice.to_vec();
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
        Some(encrypted)
    }
}

/// Decrypts bytes previously protected by `dpapi_protect` for the same Windows user account.
pub fn dpapi_unprotect(cipher: &[u8]) -> Option<String> {
    if cipher.is_empty() {
        return None;
    }
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_ptr() as *mut u8,
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_err()
        {
            return None;
        }
        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
        let decoded = String::from_utf8(slice.to_vec()).ok();
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
        decoded
    }
}

pub fn save_encrypted_api_key_at(path: &Path, key: &str) -> bool {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        return true;
    }
    let Some(cipher) = dpapi_protect(trimmed) else {
        return false;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(path, cipher).is_ok()
}

pub fn load_encrypted_api_key_at(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let decoded = dpapi_unprotect(&bytes)?;
    let trimmed = decoded.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn save_encrypted_api_key(key: &str) -> bool {
    save_encrypted_api_key_at(&key_file_path(), key)
}

pub fn load_encrypted_api_key() -> Option<String> {
    load_encrypted_api_key_at(&key_file_path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_round_trip_and_file_persistence() {
        let secret = "AIzaSyExampleKey_1234567890_Intip";
        let cipher = dpapi_protect(secret).expect("dpapi_protect");
        assert_ne!(cipher, secret.as_bytes());
        assert_eq!(dpapi_unprotect(&cipher).as_deref(), Some(secret));

        let tmp = std::env::temp_dir().join("intip_dpapi_test.key");
        assert!(save_encrypted_api_key_at(&tmp, secret));
        assert_eq!(load_encrypted_api_key_at(&tmp).as_deref(), Some(secret));
        assert!(save_encrypted_api_key_at(&tmp, ""));
        assert!(!tmp.exists());
    }
}
