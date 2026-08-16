//! Rust implementation of `gleam/bit_array`.

use base64::engine::general_purpose;
use base64::Engine;
use hex;

pub type BitArray = Vec<u8>;

pub fn from_string(x: String) -> Vec<u8> {
    x.into_bytes()
}

pub fn bit_size(x: Vec<u8>) -> i64 {
    (x.len() * 8) as i64
}

pub fn byte_size(x: Vec<u8>) -> i64 {
    x.len() as i64
}

pub fn pad_to_bytes(x: Vec<u8>) -> Vec<u8> {
    // Already byte-aligned in our representation
    x
}

pub fn append(first: Vec<u8>, second: Vec<u8>) -> Vec<u8> {
    concat(vec![first, second])
}

pub fn slice(string: Vec<u8>, position: i64, length: i64) -> Option<Vec<u8>> {
    if position < 0 || length < 0 {
        return None;
    }
    let pos = position as usize;
    let len = length as usize;
    if pos + len > string.len() {
        return None;
    }
    Some(string[pos..pos + len].to_vec())
}

pub fn is_utf8(bits: Vec<u8>) -> bool {
    std::str::from_utf8(&bits).is_ok()
}

pub fn to_string(bits: Vec<u8>) -> Option<String> {
    String::from_utf8(bits).ok()
}

pub fn concat(bit_arrays: Vec<Vec<u8>>) -> Vec<u8> {
    bit_arrays.into_iter().flatten().collect()
}

pub fn base64_encode(input: Vec<u8>, _padding: bool) -> String {
    general_purpose::STANDARD.encode(&input)
}

pub fn base64_decode(encoded: String) -> Option<Vec<u8>> {
    general_purpose::STANDARD.decode(&encoded).ok()
}

pub fn base64_url_encode(input: Vec<u8>, padding: bool) -> String {
    let mut s = general_purpose::URL_SAFE_NO_PAD.encode(&input);
    if padding {
        while !s.len().is_multiple_of(4) {
            s.push('=');
        }
    }
    s
}

pub fn base64_url_decode(encoded: String) -> Option<Vec<u8>> {
    let mut s = encoded.replace('-', "+").replace('_', "/");
    while !s.len().is_multiple_of(4) {
        s.push('=');
    }
    general_purpose::STANDARD.decode(&s).ok()
}

pub fn base16_encode(input: Vec<u8>) -> String {
    hex::encode(&input)
}

pub fn base16_decode(input: String) -> Option<Vec<u8>> {
    hex::decode(&input).ok()
}

pub fn inspect(input: Vec<u8>) -> String {
    if input.is_empty() {
        return "<<>>".to_string();
    }
    let mut out = String::from("<<");
    for (i, byte) in input.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&byte.to_string());
    }
    out.push_str(">>");
    out
}

pub fn compare(a: Vec<u8>, b: Vec<u8>) -> i64 {
    match a.cmp(&b) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

pub fn starts_with(bits: Vec<u8>, prefix: Vec<u8>) -> bool {
    bits.starts_with(&prefix)
}
