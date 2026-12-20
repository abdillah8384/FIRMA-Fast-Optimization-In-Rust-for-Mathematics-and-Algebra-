//! First Principles Security & Integrity Module for FIRMA Studio v0.4.1
//!
//! Provides defense-in-depth primitives without external unverified dependencies:
//! 1. FIPS 180-4 SHA-256 hashing & constant-time verification for binary/plugin integrity.
//! 2. Input size bounds to prevent memory-exhaustion / DoS attacks on the parser.
//! 3. Path traversal & null-byte sanitization for file operations.
//! 4. OS-native secret protection on Windows (DPAPI via `crypt32.dll`) so sensitive
//!    local configuration values are never stored in plaintext on disk.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// Maximum accepted `.frm` model source size (16 MiB).
pub const MAX_MODEL_SOURCE_BYTES: usize = 16 * 1024 * 1024;

/// Maximum accepted file size for integrity hashing (512 MiB).
pub const MAX_HASH_FILE_BYTES: u64 = 512 * 1024 * 1024;

/// Result returned to the frontend when verifying a file's SHA-256 digest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityCheckResult {
    pub path: String,
    pub sha256: String,
    pub expected_sha256: Option<String>,
    pub matches: Option<bool>,
    pub size_bytes: u64,
}

// ---------------------------------------------------------------------------
// 1. Input Size & Path Hardening
// ---------------------------------------------------------------------------

/// Reject oversized model payloads before parsing or allocating compiler buffers.
pub fn validate_model_source_size(source: &str) -> Result<(), String> {
    if source.len() > MAX_MODEL_SOURCE_BYTES {
        return Err(format!(
            "Model source exceeds maximum allowed size ({} bytes > {} bytes).",
            source.len(),
            MAX_MODEL_SOURCE_BYTES
        ));
    }
    Ok(())
}

/// Reject null bytes and parent-directory traversal (`..`) components.
pub fn validate_safe_path(raw: &str) -> Result<PathBuf, String> {
    if raw.trim().is_empty() {
        return Err("Path cannot be empty.".to_string());
    }
    if raw.contains('\0') {
        return Err("Path contains invalid null byte.".to_string());
    }
    let path = Path::new(raw);
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err("Path traversal ('..') is not allowed.".to_string());
        }
    }
    Ok(path.to_path_buf())
}

// ---------------------------------------------------------------------------
// 2. FIPS 180-4 SHA-256 (Pure Rust, Zero External Dependencies)
// ---------------------------------------------------------------------------

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Streaming FIPS 180-4 SHA-256 hasher.
pub struct Sha256 {
    state: [u32; 8],
    bit_len: u64,
    buffer: [u8; 64],
    buf_len: usize,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            bit_len: 0,
            buffer: [0u8; 64],
            buf_len: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.bit_len = self.bit_len.wrapping_add((data.len() as u64).wrapping_mul(8));
        while !data.is_empty() {
            let space = 64 - self.buf_len;
            let take = space.min(data.len());
            self.buffer[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
    }

    pub fn finalize(mut self) -> [u8; 32] {
        self.buffer[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            for b in &mut self.buffer[self.buf_len..64] {
                *b = 0;
            }
            let block = self.buffer;
            self.compress(&block);
            self.buf_len = 0;
        }
        for b in &mut self.buffer[self.buf_len..56] {
            *b = 0;
        }
        self.buffer[56..64].copy_from_slice(&self.bit_len.to_be_bytes());
        let block = self.buffer;
        self.compress(&block);

        let mut out = [0u8; 32];
        for (i, word) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K256[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

/// Encode bytes as lowercase hexadecimal.
pub fn to_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

/// Compute lowercase hex SHA-256 of an in-memory slice.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    to_hex_lower(&h.finalize())
}

/// Constant-time comparison of two ASCII hex digests (case-insensitive).
pub fn constant_time_hex_eq(a: &str, b: &str) -> bool {
    let ab = a.trim().as_bytes();
    let bb = b.trim().as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x.to_ascii_lowercase() ^ y.to_ascii_lowercase();
    }
    diff == 0
}

/// Compute SHA-256 digest and size of a file on disk, enforcing path & size guards.
pub fn verify_file_sha256(
    raw_path: &str,
    expected_sha256: Option<&str>,
) -> Result<IntegrityCheckResult, String> {
    let safe_path = validate_safe_path(raw_path)?;
    let meta = std::fs::metadata(&safe_path)
        .map_err(|e| format!("Failed to stat file '{}': {e}", safe_path.display()))?;
    if !meta.is_file() {
        return Err("Target path is not a regular file.".to_string());
    }
    if meta.len() > MAX_HASH_FILE_BYTES {
        return Err(format!(
            "File exceeds integrity verification size limit ({} bytes).",
            MAX_HASH_FILE_BYTES
        ));
    }

    let mut file = File::open(&safe_path)
        .map_err(|e| format!("Failed to open file '{}': {e}", safe_path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Failed to read file '{}': {e}", safe_path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    let digest = to_hex_lower(&hasher.finalize());
    let expected = expected_sha256.map(|s| s.trim().to_ascii_lowercase());
    let matches = expected
        .as_deref()
        .map(|exp| constant_time_hex_eq(&digest, exp));

    Ok(IntegrityCheckResult {
        path: safe_path.display().to_string(),
        sha256: digest,
        expected_sha256: expected,
        matches,
        size_bytes: meta.len(),
    })
}

// ---------------------------------------------------------------------------
// 3. OS-Native Encryption at Rest (Windows DPAPI)
// ---------------------------------------------------------------------------

#[cfg(target_os = "windows")]
mod dpapi {
    use std::ffi::c_void;
    use std::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    pub fn protect(plaintext: &[u8]) -> Result<Vec<u8>, String> {
        let mut input = DataBlob {
            cb_data: u32::try_from(plaintext.len()).map_err(|_| "Secret too large.")?,
            pb_data: plaintext.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &mut input,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err("Windows DPAPI CryptProtectData failed.".to_string());
        }
        let encrypted =
            unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec() };
        unsafe {
            LocalFree(output.pb_data as *mut c_void);
        }
        Ok(encrypted)
    }

    pub fn unprotect(ciphertext: &[u8]) -> Result<Vec<u8>, String> {
        let mut input = DataBlob {
            cb_data: u32::try_from(ciphertext.len()).map_err(|_| "Ciphertext too large.")?,
            pb_data: ciphertext.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &mut input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err("Windows DPAPI CryptUnprotectData failed.".to_string());
        }
        let decrypted =
            unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize).to_vec() };
        unsafe {
            LocalFree(output.pb_data as *mut c_void);
        }
        Ok(decrypted)
    }
}

/// Encrypt sensitive bytes bound to the current OS user account.
/// Returns a hex-encoded ciphertext string safe for local config storage.
#[cfg(target_os = "windows")]
pub fn encrypt_local_secret(plaintext: &[u8]) -> Result<String, String> {
    let ct = dpapi::protect(plaintext)?;
    Ok(to_hex_lower(&ct))
}

/// Decrypt a hex-encoded DPAPI ciphertext produced by `encrypt_local_secret`.
#[cfg(target_os = "windows")]
pub fn decrypt_local_secret(ciphertext_hex: &str) -> Result<Vec<u8>, String> {
    let ct = from_hex(ciphertext_hex)?;
    dpapi::unprotect(&ct)
}

#[cfg(not(target_os = "windows"))]
pub fn encrypt_local_secret(_plaintext: &[u8]) -> Result<String, String> {
    Err("OS-native secret encryption (DPAPI) is currently supported on Windows only.".to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn decrypt_local_secret(_ciphertext_hex: &str) -> Result<Vec<u8>, String> {
    Err("OS-native secret decryption (DPAPI) is currently supported on Windows only.".to_string())
}

#[allow(dead_code)]
fn from_hex(hex: &str) -> Result<Vec<u8>, String> {
    let s = hex.trim();
    if s.len() % 2 != 0 {
        return Err("Invalid hex length.".to_string());
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for i in (0..bytes.len()).step_by(2) {
        let pair = std::str::from_utf8(&bytes[i..i + 2]).map_err(|_| "Invalid UTF-8 in hex.")?;
        let val = u8::from_str_radix(pair, 16).map_err(|_| "Invalid hex character.")?;
        out.push(val);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn constant_time_compare_works() {
        let h = sha256_hex(b"firma-0.4.1");
        assert!(constant_time_hex_eq(&h, &h.to_ascii_uppercase()));
        assert!(!constant_time_hex_eq(&h, &sha256_hex(b"tampered")));
    }

    #[test]
    fn path_traversal_rejected() {
        assert!(validate_safe_path("../../Windows/System32/cmd.exe").is_err());
        assert!(validate_safe_path("model.frm\0.exe").is_err());
        assert!(validate_safe_path("examples/lp.frm").is_ok());
    }

    #[test]
    fn model_size_guard_enforced() {
        assert!(validate_model_source_size("model Test {}").is_ok());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dpapi_roundtrip() {
        let secret = b"firma-local-secret-check";
        let enc = encrypt_local_secret(secret).expect("DPAPI encrypt should succeed");
        assert_ne!(enc, to_hex_lower(secret));
        let dec = decrypt_local_secret(&enc).expect("DPAPI decrypt should succeed");
        assert_eq!(dec, secret);
    }
}
