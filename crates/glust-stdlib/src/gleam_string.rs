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

/// The characters Gleam's `trim` functions remove. Gleam on Erlang calls
/// `string:trim`, whose default set is Unicode's Pattern_White_Space: tab,
/// line feed, vertical tab, form feed, carriage return, space, next line
/// (U+0085), the left-to-right and right-to-left marks (U+200E, U+200F) and
/// the line and paragraph separators (U+2028, U+2029). Rust's `str::trim`
/// uses White_Space instead, which also removes a no-break space (U+00A0),
/// the em space and the ideographic space, and keeps the two marks.
fn is_pattern_white_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{000B}' | '\u{000C}' | '\r' | ' ' | '\u{0085}' | '\u{200E}'
            | '\u{200F}' | '\u{2028}' | '\u{2029}'
    )
}

pub fn trim(string: String) -> String {
    string.trim_matches(is_pattern_white_space).to_string()
}

pub fn trim_start(string: String) -> String {
    string.trim_start_matches(is_pattern_white_space).to_string()
}

pub fn trim_end(string: String) -> String {
    string.trim_end_matches(is_pattern_white_space).to_string()
}

/// An empty pattern leaves the string as it is: Gleam on Erlang calls
/// `string:replace`, which splits on the pattern, and Erlang's
/// `string:split` returns the whole string for an empty pattern (the same
/// reason `split_once` gives `Error` for one). Rust's `str::replace` would
/// put the replacement between every character.
pub fn replace(string: String, pattern: String, replacement: String) -> String {
    if pattern.is_empty() {
        return string;
    }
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

// Gleam functions added in patch 0023. Gleam counts graphemes; these count
// Unicode scalar values (`char`), which is the same for text without
// combining marks or emoji sequences.

fn chars(string: &str) -> Vec<char> {
    string.chars().collect()
}

pub fn repeat(string: String, times: i64) -> String {
    if times <= 0 {
        String::new()
    } else {
        string.repeat(times as usize)
    }
}

fn padding(string: &str, desired_length: i64, pad_string: &str) -> String {
    let missing = desired_length - string.chars().count() as i64;
    if missing <= 0 || pad_string.is_empty() {
        return String::new();
    }
    pad_string.chars().cycle().take(missing as usize).collect()
}

pub fn pad_start(string: String, desired_length: i64, pad_string: String) -> String {
    let pad = padding(&string, desired_length, &pad_string);
    pad + &string
}

pub fn pad_end(string: String, desired_length: i64, pad_string: String) -> String {
    let pad = padding(&string, desired_length, &pad_string);
    string + &pad
}

pub fn drop_start(string: String, num_graphemes: i64) -> String {
    if num_graphemes <= 0 {
        return string;
    }
    string.chars().skip(num_graphemes as usize).collect()
}

pub fn drop_end(string: String, num_graphemes: i64) -> String {
    if num_graphemes <= 0 {
        return string;
    }
    let all = chars(&string);
    let keep = all.len().saturating_sub(num_graphemes as usize);
    all[..keep].iter().collect()
}

/// As in Gleam: a negative index counts from the end; out of range gives "".
pub fn slice(string: String, idx: i64, len: i64) -> String {
    if len <= 0 {
        return String::new();
    }
    let all = chars(&string);
    let count = all.len() as i64;
    let start = if idx < 0 { count + idx } else { idx };
    if start < 0 || start >= count {
        return String::new();
    }
    let end = (start + len).min(count);
    all[start as usize..end as usize].iter().collect()
}

pub fn split_once(string: String, substring: String) -> Result<(String, String), ()> {
    match string.split_once(substring.as_str()) {
        Some((before, after)) if !substring.is_empty() => Ok((before.to_string(), after.to_string())),
        _ => Err(()),
    }
}

pub fn first(string: String) -> Result<String, ()> {
    string.chars().next().map(|c| c.to_string()).ok_or(())
}

pub fn last(string: String) -> Result<String, ()> {
    string.chars().last().map(|c| c.to_string()).ok_or(())
}

pub fn capitalise(string: String) -> String {
    let mut all = string.chars();
    match all.next() {
        Some(c) => c.to_uppercase().collect::<String>() + &all.as_str().to_lowercase(),
        None => String::new(),
    }
}

pub fn append(first: String, second: String) -> String {
    first + &second
}

pub fn to_graphemes(string: String) -> Vec<String> {
    string.chars().map(|c| c.to_string()).collect()
}

/// As in Gleam: drop everything before the first `substring`; the string is
/// unchanged when `substring` is not found.
pub fn crop(string: String, substring: String) -> String {
    match string.find(substring.as_str()) {
        Some(i) => string[i..].to_string(),
        None => string,
    }
}

#[cfg(test)]
mod added_tests {
    #[test]
    fn trim_removes_what_erlang_removes() {
        assert_eq!(super::trim("\u{00A0}nbsp\u{3000}".into()), "\u{00A0}nbsp\u{3000}");
        assert_eq!(super::trim_start("\u{200E} lrm".into()), "lrm");
        assert_eq!(super::trim(" \t\r\n\u{0085}x\u{2029}\u{000B}".into()), "x");
        assert_eq!(super::trim_end("x\u{00A0}".into()), "x\u{00A0}");
    }

    #[test]
    fn replace_with_an_empty_pattern_changes_nothing() {
        assert_eq!(super::replace("abc".into(), "".into(), "-".into()), "abc");
        assert_eq!(super::replace("aaa".into(), "a".into(), "bb".into()), "bbbbbb");
    }

    use super::*;

    #[test]
    fn padding_and_repeat() {
        assert_eq!(repeat("ab".into(), 3), "ababab");
        assert_eq!(repeat("ab".into(), 0), "");
        assert_eq!(pad_start("7".into(), 3, "0".into()), "007");
        assert_eq!(pad_end("ab".into(), 5, "xy".into()), "abxyx");
        assert_eq!(pad_start("long".into(), 2, "0".into()), "long");
    }

    #[test]
    fn dropping_and_slicing() {
        assert_eq!(drop_start("SRC-12".into(), 4), "12");
        assert_eq!(drop_end("word*".into(), 1), "word");
        assert_eq!(drop_end("ab".into(), 5), "");
        assert_eq!(slice("gleam".into(), 1, 2), "le");
        assert_eq!(slice("gleam".into(), -3, 2), "ea");
        assert_eq!(slice("gleam".into(), 9, 2), "");
        assert_eq!(slice("ñandú".into(), 3, 2), "dú");
    }

    #[test]
    fn splitting_and_ends() {
        assert_eq!(split_once("a:b:c".into(), ":".into()), Ok(("a".into(), "b:c".into())));
        assert_eq!(split_once("abc".into(), ":".into()), Err(()));
        assert_eq!(first("ñu".into()), Ok("ñ".into()));
        assert_eq!(last("".into()), Err(()));
        assert_eq!(capitalise("vERA".into()), "Vera");
        assert_eq!(crop("The harbour light".into(), "harbour".into()), "harbour light");
        assert_eq!(crop("abc".into(), "z".into()), "abc");
        assert_eq!(to_graphemes("añ".into()), vec!["a".to_string(), "ñ".to_string()]);
    }
}

/// Glust prints a value in Gleam's form at the call site, where it knows the
/// value's type (`string.inspect(x)` becomes generated code, as `echo` does).
/// This function is only reached if the generator missed a case; it then
/// prints Rust's form, marked `//rust(..)` so the gap shows.
pub fn inspect<T: std::fmt::Debug>(term: T) -> String {
    crate::gleam_inspect::rust(&term)
}

/// Gleam's `string.pop_grapheme`: the first grapheme and the rest. Like
/// `to_graphemes` here, a grapheme is one `char`, so a letter followed by
/// a combining mark comes out as two.
pub fn pop_grapheme(string: String) -> Result<(String, String), ()> {
    let mut chars = string.chars();
    let first = chars.next().ok_or(())?;
    Ok((first.to_string(), chars.as_str().to_string()))
}

#[cfg(test)]
mod pop_grapheme_tests {
    use super::*;

    #[test]
    fn pop_grapheme_splits_off_the_first() {
        assert_eq!(pop_grapheme("abc".into()), Ok(("a".into(), "bc".into())));
        assert_eq!(pop_grapheme("é!".into()), Ok(("é".into(), "!".into())));
        assert_eq!(pop_grapheme(String::new()), Err(()));
    }
}

/// Gleam's `string.to_utf_codepoints`: one codepoint per `char`.
pub fn to_utf_codepoints(string: String) -> Vec<u32> {
    string.chars().map(|c| c as u32).collect()
}

pub fn from_utf_codepoints(utf_codepoints: Vec<u32>) -> String {
    utf_codepoints.into_iter().filter_map(char::from_u32).collect()
}

/// Gleam's `string.utf_codepoint`: `Error(Nil)` for surrogates, negative
/// numbers and anything above U+10FFFF.
pub fn utf_codepoint(value: i64) -> Result<u32, ()> {
    u32::try_from(value)
        .ok()
        .and_then(char::from_u32)
        .map(|c| c as u32)
        .ok_or(())
}

pub fn utf_codepoint_to_int(cp: u32) -> i64 {
    i64::from(cp)
}

/// Gleam's `string.to_option`: `None` for the empty string.
pub fn to_option(string: String) -> Option<String> {
    if string.is_empty() { None } else { Some(string) }
}

#[cfg(test)]
mod codepoint_tests {
    use super::*;

    #[test]
    fn codepoints_round_trip() {
        assert_eq!(to_utf_codepoints("hé".to_string()), vec![104, 233]);
        assert_eq!(from_utf_codepoints(vec![104, 233]), "hé");
        assert_eq!(utf_codepoint(65), Ok(65));
        assert_eq!(utf_codepoint(0xD800), Err(()));
        assert_eq!(utf_codepoint(-1), Err(()));
        assert_eq!(utf_codepoint(0x110000), Err(()));
        assert_eq!(to_option(String::new()), None);
    }
}
