//! Rust implementation of `gleam/float`.

pub fn add(a: f64, b: f64) -> f64 {
    finite(a + b)
}

pub fn subtract(a: f64, b: f64) -> f64 {
    finite(a - b)
}

pub fn multiply(a: f64, b: f64) -> f64 {
    finite(a * b)
}

/// Gleam on Erlang has no infinite `Float`: a result too large to
/// represent raises `badarith`. Stop the same way, with the message the
/// generated `+.`, `-.`, `*.` and `/.` use (patch 0103).
pub(crate) fn finite(x: f64) -> f64 {
    if x.is_finite() {
        x
    } else {
        panic!("float overflow: the result is too large for a Float")
    }
}

/// An error when dividing by zero, as Gleam's `float.divide`.
pub fn divide(a: f64, b: f64) -> Result<f64, ()> {
    if b == 0.0 { Err(()) } else { Ok(finite(a / b)) }
}

/// A float as Gleam on Erlang writes it (`1000.0` is `1.0e3`); the rule
/// is in `gleam_inspect::float`, which `echo` uses too.
pub fn to_string(x: f64) -> String {
    crate::gleam_inspect::float(x)
}

/// A `Float`, as in Gleam's stdlib, not an `Int`.
pub fn floor(x: f64) -> f64 {
    x.floor()
}

/// A `Float`, as in Gleam's stdlib, not an `Int`.
pub fn ceiling(x: f64) -> f64 {
    x.ceil()
}

pub fn round(x: f64) -> i64 {
    whole_to_int(x.round())
}

pub fn truncate(x: f64) -> i64 {
    whole_to_int(x.trunc())
}

/// Gleam's `Int` has no limit, so `float.round(1.0e20)` is
/// 100000000000000000000. Ours is an `i64`, and `as` would quietly give
/// the nearest limit instead. Stop, as an `Int` overflow does (patch 0102).
fn whole_to_int(x: f64) -> i64 {
    // 2^63 is exact as an f64; every whole f64 below it fits.
    if x >= -9_223_372_036_854_775_808.0 && x < 9_223_372_036_854_775_808.0 {
        x as i64
    } else {
        panic!("attempt to convert a Float too large for an Int: {x}")
    }
}

pub fn absolute_value(x: f64) -> f64 {
    x.abs()
}

#[cfg(test)]
mod tests {
    #[test]
    fn whole_numbers_keep_their_point() {
        assert_eq!(super::to_string(1.0), "1.0");
        assert_eq!(super::to_string(-3.0), "-3.0");
        assert_eq!(super::to_string(2.5), "2.5");
        assert_eq!(super::to_string(0.1), "0.1");
    }

    #[test]
    fn floats_print_as_erlang_fwrite_g() {
        let cases = [
            (1.0, "1.0"),
            (2.1, "2.1"),
            (11.11, "11.11"),
            (1.0e300, "1.0e300"),
            (1.5e300, "1.5e300"),
            (1.0e-300, "1.0e-300"),
            (1.5e-300, "1.5e-300"),
            (100.0, "100.0"),
            (1000.0, "1.0e3"),
            (1024.0, "1024.0"),
            (1500.0, "1.5e3"),
            (12000.0, "1.2e4"),
            (123456.0, "123456.0"),
            (1234560.0, "1234560.0"),
            (0.5, "0.5"),
            (0.05, "0.05"),
            (0.001, "0.001"),
            (0.0001, "0.0001"),
            (0.00001, "1.0e-5"),
            (0.000123, "1.23e-4"),
            (-2.5, "-2.5"),
            (-1000.0, "-1.0e3"),
            (0.1 + 0.2, "0.30000000000000004"),
        ];
        for (value, text) in cases {
            assert_eq!(super::to_string(value), text, "{value:?}");
        }
    }

    #[test]
    fn floor_and_ceiling_are_floats_as_in_gleam() {
        assert_eq!(super::floor(2.5), 2.0);
        assert_eq!(super::floor(-1.5), -2.0);
        assert_eq!(super::ceiling(1.25), 2.0);
        assert_eq!(super::to_string(super::ceiling(-0.5)), "-0.0");
    }
}

/// Gleam's `float.parse` on Erlang: a sign, digits, a dot, digits, and an
/// optional exponent. `"1"`, `".5"` and `"1."` are errors, as there.
pub fn parse(string: String) -> Result<f64, ()> {
    let body = string.strip_prefix(['-', '+']).unwrap_or(&string);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let well_formed = match mantissa.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => false,
    } && exponent.map_or(true, |e| digits(e.strip_prefix(['-', '+']).unwrap_or(e)));
    if well_formed {
        string.parse::<f64>().map_err(|_| ())
    } else {
        Err(())
    }
}

pub fn compare(a: f64, b: f64) -> crate::gleam_order::Order {
    if a < b {
        crate::gleam_order::Order::Lt
    } else if a > b {
        crate::gleam_order::Order::Gt
    } else {
        crate::gleam_order::Order::Eq
    }
}

pub fn min(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

pub fn max(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

/// Gleam's `float.clamp`. When the bounds come the other way round, Gleam
/// swaps them, so the result is always between the two bounds.
pub fn clamp(x: f64, min_bound: f64, max_bound: f64) -> f64 {
    if min_bound >= max_bound {
        max(min(x, min_bound), max_bound)
    } else {
        max(min(x, max_bound), min_bound)
    }
}

pub fn negate(x: f64) -> f64 {
    -x
}

pub fn sum(numbers: Vec<f64>) -> f64 {
    numbers.into_iter().fold(0.0, |a, b| finite(a + b))
}

pub fn product(numbers: Vec<f64>) -> f64 {
    numbers.into_iter().fold(1.0, |a, b| finite(a * b))
}

/// An error where Gleam gives one: a negative base with a fractional
/// exponent, or zero to a negative power.
pub fn power(base: f64, exponent: f64) -> Result<f64, ()> {
    let fractional = exponent.fract() != 0.0;
    if (base < 0.0 && fractional) || (base == 0.0 && exponent < 0.0) {
        Err(())
    } else {
        Ok(finite(base.powf(exponent)))
    }
}

pub fn square_root(x: f64) -> Result<f64, ()> {
    power(x, 0.5)
}

/// The remainder with the sign of the divisor, as Gleam's `float.modulo`.
pub fn modulo(dividend: f64, divisor: f64) -> Result<f64, ()> {
    if divisor == 0.0 {
        Err(())
    } else {
        Ok(finite(dividend - divisor * finite(dividend / divisor).floor()))
    }
}

pub fn loosely_equals(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

#[cfg(test)]
mod added_tests {
    use super::*;

    #[test]
    fn functions_added_in_patch_0061() {
        assert_eq!(parse("1.5".into()), Ok(1.5));
        assert_eq!(parse("-0.25e2".into()), Ok(-25.0));
        assert_eq!(parse("1".into()), Err(()));
        assert_eq!(parse(".5".into()), Err(()));
        assert_eq!(parse("1.".into()), Err(()));
        assert_eq!(sum(vec![1.5, 2.0]), 3.5);
        assert_eq!(product(vec![]), 1.0);
        assert_eq!(clamp(5.0, 0.0, 2.0), 2.0);
        assert_eq!(power(2.0, 3.0), Ok(8.0));
        assert_eq!(power(-8.0, 0.5), Err(()));
        assert_eq!(power(0.0, -1.0), Err(()));
        assert_eq!(square_root(4.0), Ok(2.0));
        assert_eq!(square_root(-1.0), Err(()));
        assert_eq!(modulo(-5.0, 3.0), Ok(1.0));
        assert_eq!(modulo(5.0, -3.0), Ok(-1.0));
        assert_eq!(modulo(1.0, 0.0), Err(()));
        assert!(loosely_equals(0.1 + 0.2, 0.3, 0.0001));
        assert!(matches!(compare(1.0, 2.0), crate::gleam_order::Order::Lt));
    }
}

/// As Gleam's `float.to_precision`: round `x * 10^precision` to a whole
/// number, then scale back, so `to_precision(3.14159, 2)` is `3.14`.
pub fn to_precision(x: f64, precision: i64) -> f64 {
    // Gleam rounds to an `Int` with no limit and back, which for a whole
    // `Float` is the same `Float`; rounding as a `Float` keeps that for
    // numbers past our `Int` limit.
    if precision <= 0 {
        let factor = finite(10f64.powf((-precision) as f64));
        finite(finite(x / factor).round() * factor)
    } else {
        let factor = finite(10f64.powf(precision as f64));
        finite(finite(x * factor).round() / factor)
    }
}

pub fn logarithm(x: f64) -> Result<f64, ()> {
    if x <= 0.0 { Err(()) } else { Ok(x.ln()) }
}

pub fn exponential(x: f64) -> f64 {
    finite(x.exp())
}

pub fn loosely_compare(a: f64, b: f64, tolerance: f64) -> crate::gleam_order::Order {
    if loosely_equals(a, b, tolerance) {
        crate::gleam_order::Order::Eq
    } else {
        compare(a, b)
    }
}

#[cfg(test)]
mod patch_0075_tests {
    use super::*;

    #[test]
    fn divide_and_the_math_helpers_match_gleam() {
        assert_eq!(divide(3.0, 2.0), Ok(1.5));
        assert_eq!(divide(1.0, 0.0), Err(()));
        assert_eq!(to_precision(3.14159, 2), 3.14);
        assert_eq!(to_precision(1234.5, -2), 1200.0);
        assert_eq!(to_precision(2.5, 0), 3.0);
        assert_eq!(logarithm(1.0), Ok(0.0));
        assert_eq!(logarithm(0.0), Err(()));
        assert_eq!(exponential(0.0), 1.0);
        assert!(matches!(loosely_compare(1.0, 1.05, 0.1), crate::gleam_order::Order::Eq));
        assert!(matches!(loosely_compare(1.0, 2.0, 0.1), crate::gleam_order::Order::Lt));
    }
}

#[cfg(test)]
mod clamp_tests {
    use super::*;

    #[test]
    fn clamp_with_bounds_the_other_way_round_stays_between_them() {
        assert_eq!(clamp(1.5, 2.0, 3.0), 2.0);
        assert_eq!(clamp(2.5, 3.0, 2.0), 2.5);
        assert_eq!(clamp(9.0, 3.0, 2.0), 3.0);
    }
}

#[cfg(test)]
mod whole_to_int_tests {
    use super::*;

    #[test]
    fn a_whole_float_that_fits_converts() {
        assert_eq!(round(2.5), 3);
        assert_eq!(round(-2.5), -3);
        assert_eq!(truncate(-7.9), -7);
        assert_eq!(truncate(-9.223372036854775808e18), i64::MIN);
    }

    #[test]
    #[should_panic(expected = "too large for an Int")]
    fn truncate_past_the_int_limit_stops() {
        truncate(1.0e20);
    }

    #[test]
    #[should_panic(expected = "too large for an Int")]
    fn round_past_the_int_limit_stops() {
        round(-1.0e20);
    }
}

#[cfg(test)]
mod finite_tests {
    use super::*;

    #[test]
    #[should_panic(expected = "float overflow")]
    fn power_past_the_largest_float_stops() {
        let _ = power(10.0, 400.0);
    }

    #[test]
    #[should_panic(expected = "float overflow")]
    fn exponential_past_the_largest_float_stops() {
        exponential(1000.0);
    }

    #[test]
    #[should_panic(expected = "float overflow")]
    fn sum_past_the_largest_float_stops() {
        sum(vec![1.0e308, 1.0e308]);
    }

    #[test]
    #[should_panic(expected = "float overflow")]
    fn product_past_the_largest_float_stops() {
        product(vec![1.0e200, 1.0e200]);
    }

    #[test]
    fn to_precision_works_past_the_int_limit() {
        assert_eq!(to_precision(1.0e30, 2), 1.0e30);
        assert_eq!(to_precision(-1.0e25, -3), -1.0e25);
        assert_eq!(to_precision(3.14159, 2), 3.14);
        assert_eq!(to_precision(1234.5, -2), 1200.0);
    }
}

thread_local! {
    /// The state of `random`: splitmix64, seeded once per thread from the
    /// standard library's random hash keys and the clock. Erlang's `rand`
    /// seeds itself the same way, once per process, from the system.
    static RANDOM_STATE: std::cell::Cell<u64> = std::cell::Cell::new({
        use std::hash::{BuildHasher, Hasher};
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        hasher.write_u64(now);
        hasher.finish()
    });
}

/// The next 64 random bits (splitmix64). Not for secrets.
pub(crate) fn random_bits() -> u64 {
    RANDOM_STATE.with(|state| {
        let next = state.get().wrapping_add(0x9e37_79b9_7f4a_7c15);
        state.set(next);
        let mut z = next;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    })
}

/// A random float, at least 0.0 and less than 1.0, as `rand:uniform/0`.
pub fn random() -> f64 {
    // The top 53 bits make every value a multiple of 2^-53 below 1.0.
    (random_bits() >> 11) as f64 / (1u64 << 53) as f64
}
