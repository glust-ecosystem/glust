//! Gleam's text form of a value, as `echo` prints it.
//!
//! Glust keeps several Gleam types in the same Rust type (a `Dict` and a
//! `List` of pairs are both `Vec`), so the generated code picks the right
//! function here from the Gleam type, and these functions only format.
//!
//! The rules follow Gleam's own `echo` on its default target, Erlang
//! (`compiler-core/src/erlang/echo.rs` in the Gleam compiler): records print
//! without labels, a list of printable ASCII codes prints as a charlist, and a
//! bit array that is valid UTF-8 prints as a string.

/// `echo` output: the place in grey, the message, then the value, on
/// standard error, as Gleam prints it.
pub fn echo(file: &str, line: u32, message: Option<&str>, value: &str) {
    let message = message.map(|m| format!(" {m}")).unwrap_or_default();
    eprint!("\u{1b}[90m{file}:{line}\u{1b}[39m{message}\n{value}\n");
}

pub fn bool(value: bool) -> String {
    if value { "True" } else { "False" }.to_string()
}

/// A float as Gleam on Erlang writes it, for `echo`, `string.inspect` and
/// `float.to_string`: Erlang's `io_lib_format:fwrite_g`.
///
/// It takes the shortest digits that read back as the same float (Rust's
/// `{:e}` gives the same digits), then writes them plainly or with an
/// exponent, whichever needs fewer extra characters. So `1024.0` stays as
/// it is but `1000.0` is `1.0e3`, `0.001` stays but `0.00001` is
/// `1.0e-5`, and an exponent always has a digit after the point
/// (`1.0e300`, not `1e300`).
///
/// The rule that picks between the two forms is from memory of OTP's
/// `io_lib_format.erl` (`insert_decimal`); the `1.0e300` and `1.5e-300`
/// forms match the Gleam compiler's own Erlang `echo` snapshot.
pub fn float(x: f64) -> String {
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0" } else { "0.0" }.to_string();
    }
    if !x.is_finite() {
        // The BEAM has no infinity or NaN; Rust can make them, so say so.
        return format!("{x:?}");
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let scientific = format!("{:e}", x.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let exponent: i64 = exponent.parse().unwrap_or(0);
    format!("{sign}{}", insert_decimal(exponent + 1, &digits))
}

/// Erlang's `insert_decimal(Place, Digits)`: `Place` is where the point
/// goes, counted from the left of the digits.
fn insert_decimal(place: i64, digits: &str) -> String {
    let len = digits.len() as i64;
    if place == 0 {
        return format!("0.{digits}");
    }
    if place > 0 && place < len {
        let (whole, fraction) = digits.split_at(place as usize);
        return format!("{whole}.{fraction}");
    }
    let exponent = (place - 1).to_string();
    let exponent_dot = if len == 1 { 2 } else { 1 };
    let exponent_cost = exponent.len() as i64 + 1 + exponent_dot;
    let with_exponent = || match digits.split_at(1) {
        (first, "") => format!("{first}.0e{exponent}"),
        (first, rest) => format!("{first}.{rest}e{exponent}"),
    };
    if place < 0 {
        if 2 - place <= exponent_cost {
            format!("0.{}{digits}", "0".repeat((-place) as usize))
        } else {
            with_exponent()
        }
    } else if place - len + 2 <= exponent_cost {
        format!("{digits}{}.0", "0".repeat((place - len) as usize))
    } else {
        with_exponent()
    }
}

/// A string in double quotes, with Gleam's escapes.
pub fn string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 32 || ((c as u32) > 126 && (c as u32) < 160) => {
                out.push_str(&format!("\\u{{{:04X}}}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A list whose items are already in text form: `[1, 2]`.
pub fn list(items: Vec<String>) -> String {
    format!("[{}]", items.join(", "))
}

/// A `List(Int)`. When every item is a printable ASCII code (32 to 126),
/// Erlang reads the list as a charlist, and Gleam prints it as one.
pub fn int_list(items: &[i64]) -> String {
    if !items.is_empty() && items.iter().all(|i| (32..=126).contains(i)) {
        let text: String = items.iter().map(|&i| i as u8 as char).collect();
        return format!("charlist.from_string(\"{text}\")");
    }
    list(items.iter().map(|i| i.to_string()).collect())
}

/// A tuple whose items are already in text form: `#(1, "a")`.
pub fn tuple(items: Vec<String>) -> String {
    format!("#({})", items.join(", "))
}

/// A record: `Name` alone without fields, else `Name(a, b)` (no labels).
pub fn record(name: &str, fields: Vec<String>) -> String {
    if fields.is_empty() {
        name.to_string()
    } else {
        format!("{name}({})", fields.join(", "))
    }
}

/// A bit array. On Erlang a bit array is a binary, and a binary that is
/// valid UTF-8 prints as a string; any other prints as its bytes.
pub fn bit_array(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => string(text),
        Err(_) => format!(
            "<<{}>>",
            bytes.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// A dict, its pairs in text form. Erlang lists a map in key order: numbers
/// by value (`numeric_keys`), anything else here by its text form.
pub fn dict(mut pairs: Vec<(String, String)>, numeric_keys: bool) -> String {
    if numeric_keys {
        pairs.sort_by(|a, b| {
            let (x, y) = (a.0.parse::<f64>(), b.0.parse::<f64>());
            match (x, y) {
                (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
                _ => a.0.cmp(&b.0),
            }
        });
    } else {
        pairs.sort();
    }
    let items = pairs
        .into_iter()
        .map(|(k, v)| format!("#({k}, {v})"))
        .collect::<Vec<_>>();
    format!("dict.from_list([{}])", items.join(", "))
}

/// A set, its members in text form. On Erlang a Gleam set is the record
/// `Set(dict: Dict(member, Token))` with the token `[]`, and `echo` has no
/// special case for it, so it prints as that record around its dict.
pub fn set(members: Vec<String>, numeric_members: bool) -> String {
    let pairs = members.into_iter().map(|m| (m, "[]".to_string())).collect();
    format!("Set({})", dict(pairs, numeric_members))
}

/// A function with `arity` arguments: `//fn(a, b) { ... }`.
pub fn function(arity: usize) -> String {
    let names = (0..arity)
        .map(|i| ((b'a' + i as u8) as char).to_string())
        .collect::<Vec<_>>();
    format!("//fn({}) {{ ... }}", names.join(", "))
}

/// A value that has no Gleam form here (an external type, or a type
/// parameter whose type is not known where `echo` is): its Rust debug form,
/// marked like Gleam's own `//erl(...)` and `//js(...)`.
pub fn rust(value: &impl std::fmt::Debug) -> String {
    format!("//rust({value:?})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_print_as_gleam_does_on_erlang() {
        assert_eq!(bool(true), "True");
        assert_eq!(float(1.0), "1.0");
        assert_eq!(float(-0.5), "-0.5");
        assert_eq!(float(1e20), "1.0e20");
        assert_eq!(string("a\"b\\c\n\u{1}é"), "\"a\\\"b\\\\c\\n\\u{0001}é\"");
        assert_eq!(int_list(&[]), "[]");
        assert_eq!(int_list(&[1, 2]), "[1, 2]");
        assert_eq!(int_list(&[72, 105]), "charlist.from_string(\"Hi\")");
        assert_eq!(tuple(vec!["1".into(), "\"a\"".into()]), "#(1, \"a\")");
        assert_eq!(record("Leaf", vec![]), "Leaf");
        assert_eq!(record("Node", vec!["Leaf".into(), "1".into()]), "Node(Leaf, 1)");
        assert_eq!(bit_array(&[104, 105]), "\"hi\"");
        assert_eq!(bit_array(&[255, 1]), "<<255, 1>>");
        assert_eq!(
            dict(vec![("10".into(), "a".into()), ("9".into(), "b".into())], true),
            "dict.from_list([#(9, b), #(10, a)])"
        );
        assert_eq!(function(2), "//fn(a, b) { ... }");
        assert_eq!(function(0), "//fn() { ... }");
    }
}

#[cfg(test)]
mod set_tests {
    use super::*;

    #[test]
    fn a_set_prints_as_the_erlang_record_around_its_dict() {
        let members = vec!["10".to_string(), "2".to_string()];
        assert_eq!(set(members, true), "Set(dict.from_list([#(2, []), #(10, [])]))");
        assert_eq!(set(Vec::new(), false), "Set(dict.from_list([]))");
    }
}
