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

/// Gleam's `bit_array.slice`: a negative `length` takes bytes before
/// `position`, as Erlang's `binary:part` does.
pub fn slice(string: Vec<u8>, position: i64, length: i64) -> Result<Vec<u8>, ()> {
    let (start, end) = if length < 0 {
        (position + length, position)
    } else {
        (position, position + length)
    };
    if start < 0 || end > string.len() as i64 {
        return Err(());
    }
    Ok(string[start as usize..end as usize].to_vec())
}

pub fn is_utf8(bits: Vec<u8>) -> bool {
    std::str::from_utf8(&bits).is_ok()
}

pub fn to_string(bits: Vec<u8>) -> Result<String, ()> {
    String::from_utf8(bits).map_err(|_| ())
}

pub fn concat(bit_arrays: Vec<Vec<u8>>) -> Vec<u8> {
    bit_arrays.into_iter().flatten().collect()
}

pub fn base64_encode(input: Vec<u8>, padding: bool) -> String {
    if padding {
        general_purpose::STANDARD.encode(&input)
    } else {
        general_purpose::STANDARD_NO_PAD.encode(&input)
    }
}

/// Accepts the text with or without `=` padding.
pub fn base64_decode(encoded: String) -> Result<Vec<u8>, ()> {
    let mut s = encoded;
    while !s.len().is_multiple_of(4) {
        s.push('=');
    }
    general_purpose::STANDARD.decode(&s).map_err(|_| ())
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

pub fn base64_url_decode(encoded: String) -> Result<Vec<u8>, ()> {
    let mut s = encoded.replace('-', "+").replace('_', "/");
    while !s.len().is_multiple_of(4) {
        s.push('=');
    }
    general_purpose::STANDARD.decode(&s).map_err(|_| ())
}

/// Upper-case, as Erlang's `binary:encode_hex`.
pub fn base16_encode(input: Vec<u8>) -> String {
    hex::encode_upper(&input)
}

pub fn base16_decode(input: String) -> Result<Vec<u8>, ()> {
    hex::decode(&input).map_err(|_| ())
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

pub fn compare(a: Vec<u8>, b: Vec<u8>) -> crate::gleam_order::Order {
    match a.cmp(&b) {
        std::cmp::Ordering::Less => crate::gleam_order::Order::Lt,
        std::cmp::Ordering::Equal => crate::gleam_order::Order::Eq,
        std::cmp::Ordering::Greater => crate::gleam_order::Order::Gt,
    }
}

pub fn starts_with(bits: Vec<u8>, prefix: Vec<u8>) -> bool {
    bits.starts_with(&prefix)
}

#[cfg(test)]
mod gleam_shape_tests {
    use super::*;

    #[test]
    fn results_padding_and_case_match_gleam() {
        assert_eq!(slice(b"hello".to_vec(), 1, 2), Ok(b"el".to_vec()));
        assert_eq!(slice(b"hello".to_vec(), 3, -2), Ok(b"el".to_vec()));
        assert_eq!(slice(b"hello".to_vec(), 4, 3), Err(()));
        assert_eq!(to_string(vec![255]), Err(()));
        assert_eq!(base64_encode(b"hi".to_vec(), false), "aGk");
        assert_eq!(base64_encode(b"hi".to_vec(), true), "aGk=");
        assert_eq!(base64_decode("aGk".to_string()), Ok(b"hi".to_vec()));
        assert_eq!(base16_encode(vec![1, 171]), "01AB");
        assert_eq!(base16_decode("01ab".to_string()), Ok(vec![1, 171]));
        assert_eq!(compare(vec![1, 2], vec![1, 3]), crate::gleam_order::Order::Lt);
    }
}
