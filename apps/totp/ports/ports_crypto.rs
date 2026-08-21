// Crypto ports: RFC 6238 TOTP, base32, SHA-256, and ChaCha20-Poly1305 AEAD.
// Called from Gleam via `@external(erlang, "ports_crypto", ...)`.

use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce};
use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Digest, Sha256};

type HmacSha1 = Hmac<Sha1>;

pub fn hmac_sha1(key: Vec<u8>, data: Vec<u8>) -> Vec<u8> {
    let mut mac = <HmacSha1 as KeyInit>::new_from_slice(&key).expect("HMAC accepts any key length");
    mac.update(&data);
    mac.finalize().into_bytes().to_vec()
}

/// RFC 6238: HMAC-SHA1-based one-time password for a time counter.
pub fn totp(secret: Vec<u8>, counter: i64, digits: i64) -> String {
    let t = counter as u64;
    let mut msg = [0u8; 8];
    for i in 0..8 {
        msg[7 - i] = ((t >> (8 * i)) & 0xff) as u8;
    }
    let hash = hmac_sha1(secret, msg.to_vec());
    let offset = (hash[hash.len() - 1] & 0x0f) as usize;
    let code = ((hash[offset] as u32 & 0x7f) << 24)
        | ((hash[offset + 1] as u32) << 16)
        | ((hash[offset + 2] as u32) << 8)
        | (hash[offset + 3] as u32);
    let modulus = 10u32.pow(digits.max(1) as u32);
    format!("{:0width$}", code % modulus, width = digits.max(1) as usize)
}

pub fn sha256(data: Vec<u8>) -> Vec<u8> {
    let mut hasher = Sha256::new();
    hasher.update(&data);
    hasher.finalize().to_vec()
}

pub fn base32_encode(data: Vec<u8>) -> String {
    BASE32_NOPAD.encode(&data)
}

pub fn base32_decode(encoded: String) -> Result<Vec<u8>, String> {
    let cleaned: String = encoded.chars().filter(|c| !c.is_whitespace()).collect();
    let cleaned = cleaned.trim_end_matches('=').to_uppercase();
    BASE32_NOPAD
        .decode(cleaned.as_bytes())
        .map_err(|e| format!("invalid base32: {e}"))
}

/// AEAD encrypt. The returned ciphertext is `nonce || ciphertext`, so decrypt
/// needs no extra state. The key is truncated/padded to 32 bytes (SHA-256 of
/// the passphrase works directly).
pub fn encrypt(key: Vec<u8>, plaintext: Vec<u8>) -> Result<Vec<u8>, String> {
    let mut k = [0u8; 32];
    let n = key.len().min(32);
    k[..n].copy_from_slice(&key[..n]);
    let mut hasher = Sha256::new();
    hasher.update(&k);
    hasher.update(&plaintext);
    let digest = hasher.finalize();
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&digest[..12]);
    let cipher = ChaCha20Poly1305::new(&k.into());
    let ct = cipher
        .encrypt(&Nonce::from(nonce), Payload { msg: &plaintext, aad: &[] })
        .map_err(|e| format!("encryption failed: {e}"))?;
    let mut out = nonce.to_vec();
    out.extend_from_slice(&ct);
    Ok(out)
}

pub fn decrypt(key: Vec<u8>, data: Vec<u8>) -> Result<Vec<u8>, String> {
    if data.len() < 12 {
        return Err("ciphertext too short".to_string());
    }
    let mut k = [0u8; 32];
    let n = key.len().min(32);
    k[..n].copy_from_slice(&key[..n]);
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&data[..12]);
    let cipher = ChaCha20Poly1305::new(&k.into());
    cipher
        .decrypt(&Nonce::from(nonce), Payload { msg: &data[12..], aad: &[] })
        .map_err(|e| format!("decryption failed: {e}"))
}