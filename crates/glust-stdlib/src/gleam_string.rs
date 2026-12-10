//! Rust implementation of `gleam/string`.

pub fn concat(strings: Vec<String>) -> String {
    strings.join("")
}

pub fn length(string: String) -> i64 {
    string.chars().count() as i64
}

pub fn byte_size(string: String) -> i64 {
    string.len() as i64
}

pub fn is_empty(string: String) -> bool {
    string.is_empty()
}

pub fn starts_with(string: String, prefix: String) -> bool {
    string.starts_with(&prefix)
}

pub fn ends_with(string: String, suffix: String) -> bool {
    string.ends_with(&suffix)
}

pub fn contains(string: String, substring: String) -> bool {
    string.contains(&substring)
}

pub fn trim(string: String) -> String {
    string.trim().to_string()
}

pub fn trim_start(string: String) -> String {
    string.trim_start().to_string()
}

pub fn trim_end(string: String) -> String {
    string.trim_end().to_string()
}

pub fn replace(string: String, pattern: String, replacement: String) -> String {
    string.replace(&pattern, &replacement)
}

pub fn split(string: String, separator: String) -> Vec<String> {
    if separator.is_empty() {
        string.chars().map(|c| c.to_string()).collect()
    } else {
        string.split(&separator).map(|s| s.to_string()).collect()
    }
}

pub fn uppercase(string: String) -> String {
    string.to_uppercase()
}

pub fn lowercase(string: String) -> String {
    string.to_lowercase()
}

pub fn reverse(string: String) -> String {
    string.chars().rev().collect()
}

pub fn at(string: String, index: i64) -> Option<String> {
    if index < 0 {
        return None;
    }
    string.chars().nth(index as usize).map(|c| c.to_string())
}

pub fn substring(string: String, start: i64, end: i64) -> String {
    let chars: Vec<char> = string.chars().collect();
    let start = start.max(0) as usize;
    let end = end.min(chars.len() as i64) as usize;
    if start >= end || start >= chars.len() {
        return String::new();
    }
    chars[start..end].iter().collect()
}

pub fn join(strings: Vec<String>, with: String) -> String {
    strings.join(&with)
}

pub fn compare(a: String, b: String) -> crate::gleam_order::Order {
    match a.cmp(&b) {
        std::cmp::Ordering::Less => crate::gleam_order::Order::Lt,
        std::cmp::Ordering::Equal => crate::gleam_order::Order::Eq,
        std::cmp::Ordering::Greater => crate::gleam_order::Order::Gt,
    }
}
