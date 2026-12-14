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

/// A Gleam crash: a `panic`, `todo`, `assert` or `let assert` that failed.
#[derive(Debug, Clone, PartialEq)]
pub struct Crash {
    /// `panic`, `todo`, `assert` or `let assert`.
    pub kind: &'static str,
    /// The source file as Gleam names it (`src/app.gleam`).
    pub file: &'static str,
    /// The Gleam module (`app`, `outline/parse`).
    pub module: &'static str,
    pub function: &'static str,
    pub line: u32,
    pub message: String,
    /// The Gleam text of the value a `let assert` did not match.
    pub value: Option<String>,
    /// For an error raised outside Gleam (kind `Erlang error`): the
    /// Erlang reason as Gleam prints it (`Badarith`) and the Erlang
    /// function that raised it (`erlang.*`).
    pub outside: Option<(&'static str, &'static str)>,
}

thread_local! {
    static LAST_CRASH: std::cell::RefCell<Option<Crash>> = const { std::cell::RefCell::new(None) };
}

static CRASHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Stop the program for a Gleam crash. The panic carries the message (so a
/// test runner that catches it can show it); the details wait in a
/// thread-local for the hook that `report_crashes` installs.
pub fn crash(
    kind: &'static str,
    file: &'static str,
    module: &'static str,
    function: &'static str,
    line: u32,
    message: Option<String>,
    value: Option<String>,
) -> ! {
    let message = message.unwrap_or_else(|| default_message(kind).to_string());
    let crash = Crash { kind, file, module, function, line, message: message.clone(), value, outside: None };
    LAST_CRASH.with(|last| *last.borrow_mut() = Some(crash));
    std::panic::panic_any(message)
}

/// Stop the program where Erlang would raise `badarith` for a `Float`
/// operator: its result is too large to represent (Gleam on Erlang has no
/// infinite `Float`). `operator` is the Erlang operator (`*`, `+`, `-`,
/// `/`); `gleam run` reports it as an error outside Gleam, with the
/// operator's frame on top.
pub fn float_overflow(
    operator: &'static str,
    file: &'static str,
    module: &'static str,
    function: &'static str,
    line: u32,
) -> ! {
    let erlang_function = match operator {
        "*" => "erlang.*",
        "+" => "erlang.+",
        "-" => "erlang.-",
        _ => "erlang./",
    };
    let message = "An error occurred outside of Gleam.".to_string();
    let crash = Crash {
        kind: "Erlang error",
        file,
        module,
        function,
        line,
        message: message.clone(),
        value: None,
        outside: Some(("Badarith", erlang_function)),
    };
    LAST_CRASH.with(|last| *last.borrow_mut() = Some(crash));
    std::panic::panic_any(format!("float overflow: {message}"))
}

/// The details of the last Gleam crash on this thread, taken (so the
/// next crash starts clean). `glust test` uses this to say where a test
/// failed and, for `let assert`, the value that did not match.
pub fn take_crash() -> Option<Crash> {
    LAST_CRASH.with(|last| last.borrow_mut().take())
}

/// The message Gleam gives a crash that has no `as "..."` of its own
/// (`compiler-core/src/erlang.rs`).
pub fn default_message(kind: &str) -> &'static str {
    match kind {
        "panic" => "`panic` expression evaluated.",
        "todo" => "`todo` expression evaluated. This code has not yet been implemented.",
        "let assert" => "Pattern match failed, no pattern matched the value.",
        _ => "Assertion failed.",
    }
}

/// The report `gleam run` prints for a crash on Erlang (its
/// `gleam@@main.erl`): the kind in red, the message, the unmatched value
/// for `let assert`, then the stack trace. Glust has no Gleam stack trace,
/// so only the frame where the crash happened is listed; Erlang lists the
/// callers too.
pub fn report(crash: &Crash) -> String {
    let (details, top) = match (&crash.value, crash.outside) {
        (Some(value), _) => (format!("unmatched value:\n  {value}\n\n"), String::new()),
        // `error_details` and `error_frame` of gleam@@main.erl for an
        // Erlang error: the reason, and the raising BIF with no source.
        (None, Some((reason, function))) => (
            format!("erlang:error({reason})\n\n"),
            format!("  {function}\u{1b}[90m unknown source\u{1b}[0m\n"),
        ),
        (None, None) => (String::new(), String::new()),
    };
    format!(
        "\u{1b}[31;1mruntime error\u{1b}[39m: {}\u{1b}[0m\n\n{}\n\n{details}stacktrace:\n{top}  {}.{}\u{1b}[90m {}:{}\u{1b}[0m\n\n",
        crash.kind, crash.message, crash.module, crash.function, crash.file, crash.line
    )
}

/// Install a panic hook that prints a Gleam crash as `gleam run` does. Any
/// other panic (a Rust one, such as an integer overflow) keeps Rust's own
/// report.
pub fn report_crashes() {
    let rust_report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        match LAST_CRASH.with(|last| last.borrow_mut().take()) {
            Some(crash) => {
                CRASHED.store(true, std::sync::atomic::Ordering::SeqCst);
                eprint!("{}", report(&crash));
            }
            None => rust_report(info),
        }
    }));
}

/// Whether the program stopped for a Gleam crash: `gleam run` then exits
/// with status 1.
pub fn crashed() -> bool {
    CRASHED.load(std::sync::atomic::Ordering::SeqCst)
}

/// The 16-bit float (IEEE 754 binary16) nearest to `x`, rounding ties to
/// even, for a `float-size(16)` bit array segment; `None` when `x` is too
/// large for 16 bits (Erlang raises `badarg` there).
pub fn f16_bits(x: f64) -> Option<u16> {
    if !x.is_finite() {
        return None;
    }
    let sign: u16 = if x.is_sign_negative() { 0x8000 } else { 0 };
    let a = x.abs();
    if a == 0.0 {
        return Some(sign);
    }
    // 65504 is the largest 16-bit float; from 65520 up, rounding gives inf.
    if a >= 65520.0 {
        return None;
    }
    if a < 6.103_515_625e-5 {
        // Below the smallest normal (2^-14): a count of 2^-24 steps. A count
        // of 1024 is the smallest normal's bits, which is right.
        return Some(sign | (a * 16_777_216.0).round_ties_even() as u16);
    }
    let mut exponent = ((a.to_bits() >> 52) & 0x7ff) as i32 - 1023;
    let mut fraction = ((a / 2f64.powi(exponent) - 1.0) * 1024.0).round_ties_even() as u16;
    if fraction == 1024 {
        exponent += 1;
        fraction = 0;
    }
    Some(sign | (((exponent + 15) as u16) << 10) | fraction)
}

/// The value of a 16-bit float; infinities and NaN come back as they are,
/// so a reader can refuse them as Erlang does.
pub fn f16_value(bits: u16) -> f64 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f64::from(bits & 0x3ff);
    match exponent {
        0 => sign * fraction * 2f64.powi(-24),
        31 if fraction == 0.0 => sign * f64::INFINITY,
        31 => f64::NAN,
        _ => sign * (1.0 + fraction / 1024.0) * 2f64.powi(exponent - 15),
    }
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

#[cfg(test)]
mod crash_tests {
    use super::*;

    /// The layout of `gleam@@main.erl` in the Gleam compiler: red kind,
    /// message, unmatched value (only for `let assert`), stack trace frame
    /// with the place in grey.
    #[test]
    fn a_crash_report_follows_gleam_run() {
        let crash = Crash {
            kind: "let assert",
            file: "src/app.gleam",
            module: "app/parse",
            function: "line",
            line: 12,
            message: default_message("let assert").to_string(),
            value: Some("Error(Nil)".to_string()),
            outside: None,
        };
        assert_eq!(
            report(&crash),
            "\u{1b}[31;1mruntime error\u{1b}[39m: let assert\u{1b}[0m\n\n\
             Pattern match failed, no pattern matched the value.\n\n\
             unmatched value:\n  Error(Nil)\n\n\
             stacktrace:\n  app/parse.line\u{1b}[90m src/app.gleam:12\u{1b}[0m\n\n"
        );
        let panic = Crash { kind: "panic", value: None, message: "boom".into(), ..crash };
        assert_eq!(
            report(&panic),
            "\u{1b}[31;1mruntime error\u{1b}[39m: panic\u{1b}[0m\n\nboom\n\n\
             stacktrace:\n  app/parse.line\u{1b}[90m src/app.gleam:12\u{1b}[0m\n\n"
        );
        assert_eq!(default_message("todo"), "`todo` expression evaluated. This code has not yet been implemented.");
    }

    /// G0.18: 16-bit floats in bit arrays.
    #[test]
    fn sixteen_bit_floats_round_and_read_back() {
        for (x, bits) in [
            (1.0, 0x3c00u16),
            (-2.0, 0xc000),
            (0.5, 0x3800),
            (65504.0, 0x7bff),
            (0.1, 0x2e66),
            (1.0e-7, 0x0002),
            (6.0e-8, 0x0001),
            (0.0, 0x0000),
            (1.0 + 1.0 / 2048.0, 0x3c00), // a tie rounds to even
            (1.0 + 3.0 / 2048.0, 0x3c02),
        ] {
            assert_eq!(f16_bits(x), Some(bits), "{x}");
        }
        assert_eq!(f16_bits(65520.0), None);
        assert_eq!(f16_bits(1.0e10), None);
        assert_eq!(f16_value(0x3c00), 1.0);
        assert_eq!(f16_value(0x2e66), 0.0999755859375);
        assert_eq!(f16_value(0x0001), 2f64.powi(-24));
        assert_eq!(f16_value(0x7bff), 65504.0);
        assert!(f16_value(0x7c00).is_infinite());
        assert!(f16_value(0x7e00).is_nan());
    }

    /// G0.100: a Float operator's overflow is `badarith` on Erlang, which
    /// `gleam run` reports as an error outside Gleam, the operator's frame
    /// first.
    #[test]
    fn a_float_overflow_is_reported_as_badarith() {
        let caught = std::panic::catch_unwind(|| float_overflow("*", "src/app.gleam", "app", "grow", 4));
        assert!(caught.is_err());
        let crash = take_crash().expect("the crash is kept for the report");
        assert_eq!(
            report(&crash),
            "\u{1b}[31;1mruntime error\u{1b}[39m: Erlang error\u{1b}[0m\n\n\
             An error occurred outside of Gleam.\n\n\
             erlang:error(Badarith)\n\n\
             stacktrace:\n  erlang.*\u{1b}[90m unknown source\u{1b}[0m\n  \
             app.grow\u{1b}[90m src/app.gleam:4\u{1b}[0m\n\n"
        );
    }
}
