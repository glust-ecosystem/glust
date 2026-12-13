//! Rust implementation of `gleam/int`.

pub fn add(a: i64, b: i64) -> i64 {
    a + b
}

pub fn subtract(a: i64, b: i64) -> i64 {
    a - b
}

pub fn multiply(a: i64, b: i64) -> i64 {
    a * b
}

pub fn divide(a: i64, b: i64) -> Result<i64, ()> {
    if b == 0 {
        Err(())
    } else {
        Ok(a / b)
    }
}

pub fn remainder(a: i64, b: i64) -> Result<i64, ()> {
    if b == 0 {
        Err(())
    } else {
        Ok(a % b)
    }
}

pub fn to_string(x: i64) -> String {
    x.to_string()
}

pub fn to_float(x: i64) -> f64 {
    x as f64
}

pub fn absolute_value(x: i64) -> i64 {
    x.abs()
}

pub fn min(a: i64, b: i64) -> i64 {
    a.min(b)
}

pub fn max(a: i64, b: i64) -> i64 {
    a.max(b)
}

pub fn compare(a: i64, b: i64) -> crate::gleam_order::Order {
    match a.cmp(&b) {
        std::cmp::Ordering::Less => crate::gleam_order::Order::Lt,
        std::cmp::Ordering::Equal => crate::gleam_order::Order::Eq,
        std::cmp::Ordering::Greater => crate::gleam_order::Order::Gt,
    }
}

/// Gleam's `int.clamp`. When the bounds come the other way round, Gleam
/// swaps them, so the result is always between the two bounds.
pub fn clamp(x: i64, min_bound: i64, max_bound: i64) -> i64 {
    if min_bound >= max_bound {
        x.min(min_bound).max(max_bound)
    } else {
        x.min(max_bound).max(min_bound)
    }
}

pub fn parse(string: String) -> Result<i64, ()> {
    string.parse().map_err(|_| ())
}

/// A random integer from 0 up to, not including, `max` (for a negative
/// `max`, from `max` up to 0), computed as gleam_stdlib does:
/// `float.random() *. to_float(max)`, floored and rounded.
pub fn random(max: i64) -> i64 {
    crate::gleam_float::round(crate::gleam_float::floor(crate::gleam_float::random() * max as f64))
}

pub fn to_base(x: i64, base: i64) -> String {
    if x == 0 {
        return "0".to_string();
    }
    let negative = x < 0;
    let mut n = x.unsigned_abs();
    let b = base as u64;
    let mut digits = Vec::new();
    while n > 0 {
        let digit = (n % b) as u8;
        let ch = if digit < 10 {
            b'0' + digit
        } else {
            b'a' + digit - 10
        };
        digits.push(ch as char);
        n /= b;
    }
    if negative {
        digits.push('-');
    }
    digits.reverse();
    digits.into_iter().collect()
}

pub fn byte_size(_x: i64) -> i64 {
    std::mem::size_of::<i64>() as i64
}

pub fn bit_size(_x: i64) -> i64 {
    std::mem::size_of::<i64>() as i64 * 8
}

// Added in patch 0033: the rest of Gleam's `gleam/int` that Glust can
// express, with Gleam's results (`Error(Nil)` where Gleam has one).

pub fn is_even(x: i64) -> bool {
    x % 2 == 0
}

pub fn is_odd(x: i64) -> bool {
    x % 2 != 0
}

pub fn negate(x: i64) -> i64 {
    -x
}

pub fn sum(numbers: Vec<i64>) -> i64 {
    numbers.into_iter().sum()
}

pub fn product(numbers: Vec<i64>) -> i64 {
    numbers.into_iter().product()
}

/// `Error(Nil)` for a fractional power of a negative base, or a negative
/// power of zero, as Gleam's.
pub fn power(base: i64, exponent: f64) -> Result<f64, ()> {
    let fractional = exponent.fract() != 0.0;
    if (base < 0 && fractional) || (base == 0 && exponent < 0.0) {
        return Err(());
    }
    Ok(crate::gleam_float::finite((base as f64).powf(exponent)))
}

pub fn square_root(x: i64) -> Result<f64, ()> {
    if x < 0 {
        Err(())
    } else {
        Ok((x as f64).sqrt())
    }
}

/// The remainder with the sign of the divisor: `modulo(-13, 4)` is `Ok(3)`.
pub fn modulo(dividend: i64, divisor: i64) -> Result<i64, ()> {
    if divisor == 0 {
        return Err(());
    }
    let r = dividend % divisor;
    if r != 0 && (r < 0) != (divisor < 0) {
        Ok(r + divisor)
    } else {
        Ok(r)
    }
}

/// Division rounded down: `floor_divide(-7, 2)` is `Ok(-4)`.
pub fn floor_divide(dividend: i64, divisor: i64) -> Result<i64, ()> {
    if divisor == 0 {
        return Err(());
    }
    let quotient = dividend / divisor;
    if (dividend % divisor != 0) && ((dividend < 0) != (divisor < 0)) {
        Ok(quotient - 1)
    } else {
        Ok(quotient)
    }
}

/// Upper-case letters, as Gleam's: `to_base_string(255, 16)` is `Ok("FF")`.
pub fn to_base_string(x: i64, base: i64) -> Result<String, ()> {
    if !(2..=36).contains(&base) {
        return Err(());
    }
    Ok(to_base(x, base).to_uppercase())
}

pub fn to_base2(x: i64) -> String {
    to_base(x, 2)
}

pub fn to_base8(x: i64) -> String {
    to_base(x, 8)
}

pub fn to_base16(x: i64) -> String {
    to_base(x, 16).to_uppercase()
}

pub fn to_base36(x: i64) -> String {
    to_base(x, 36).to_uppercase()
}

/// Letters in either case and an optional sign.
pub fn base_parse(string: String, base: i64) -> Result<i64, ()> {
    if !(2..=36).contains(&base) {
        return Err(());
    }
    i64::from_str_radix(&string, base as u32).map_err(|_| ())
}

/// `digits(-234, 10)` is `Ok([-2, -3, -4])`, as Gleam's.
pub fn digits(number: i64, base: i64) -> Result<Vec<i64>, ()> {
    if base < 2 {
        return Err(());
    }
    if number == 0 {
        return Ok(vec![0]);
    }
    let mut n = number;
    let mut out = Vec::new();
    while n != 0 {
        out.push(n % base);
        n /= base;
    }
    out.reverse();
    Ok(out)
}

pub fn undigits(numbers: Vec<i64>, base: i64) -> Result<i64, ()> {
    if base < 2 {
        return Err(());
    }
    let mut result: i64 = 0;
    for d in numbers {
        if d >= base {
            return Err(());
        }
        result = result
            .checked_mul(base)
            .and_then(|r| r.checked_add(d))
            .ok_or(())?;
    }
    Ok(result)
}

#[cfg(test)]
mod added_tests {
    use super::*;

    #[test]
    fn parity_and_sums() {
        assert!(is_even(-4) && is_odd(-3) && !is_odd(0));
        assert_eq!(negate(5), -5);
        assert_eq!(sum(vec![1, 2, 3]), 6);
        assert_eq!(product(vec![]), 1);
        assert_eq!(product(vec![2, 3]), 6);
    }

    #[test]
    fn powers_and_roots() {
        assert_eq!(power(2, 2.0), Ok(4.0));
        assert_eq!(power(4, 0.5), Ok(2.0));
        assert_eq!(power(-8, 0.5), Err(()));
        assert_eq!(power(0, -1.0), Err(()));
        assert_eq!(square_root(9), Ok(3.0));
        assert_eq!(square_root(-1), Err(()));
    }

    #[test]
    fn floored_division() {
        assert_eq!(modulo(13, 4), Ok(1));
        assert_eq!(modulo(-13, 4), Ok(3));
        assert_eq!(modulo(13, -4), Ok(-3));
        assert_eq!(modulo(-13, -4), Ok(-1));
        assert_eq!(modulo(1, 0), Err(()));
        assert_eq!(floor_divide(7, 2), Ok(3));
        assert_eq!(floor_divide(-7, 2), Ok(-4));
        assert_eq!(floor_divide(7, -2), Ok(-4));
        assert_eq!(floor_divide(-8, 2), Ok(-4));
        assert_eq!(floor_divide(1, 0), Err(()));
    }

    #[test]
    fn bases_and_digits() {
        assert_eq!(to_base_string(255, 16), Ok("FF".to_string()));
        assert_eq!(to_base_string(-5, 2), Ok("-101".to_string()));
        assert_eq!(to_base_string(5, 1), Err(()));
        assert_eq!(to_base16(48879), "BEEF");
        assert_eq!(to_base2(5), "101");
        assert_eq!(to_base8(8), "10");
        assert_eq!(to_base36(35), "Z");
        assert_eq!(base_parse("ff".to_string(), 16), Ok(255));
        assert_eq!(base_parse("-101".to_string(), 2), Ok(-5));
        assert_eq!(base_parse("9".to_string(), 8), Err(()));
        assert_eq!(digits(234, 10), Ok(vec![2, 3, 4]));
        assert_eq!(digits(-234, 10), Ok(vec![-2, -3, -4]));
        assert_eq!(digits(5, 1), Err(()));
        assert_eq!(undigits(vec![2, 3, 4], 10), Ok(234));
        assert_eq!(undigits(vec![1, 2], 2), Err(()));
    }
}

pub fn bitwise_and(x: i64, y: i64) -> i64 {
    x & y
}

pub fn bitwise_or(x: i64, y: i64) -> i64 {
    x | y
}

pub fn bitwise_exclusive_or(x: i64, y: i64) -> i64 {
    x ^ y
}

pub fn bitwise_not(x: i64) -> i64 {
    !x
}

/// Erlang's `bsl`: a negative shift goes right. Bits shifted past 64 are
/// lost, as Glust's `Int` is 64 bits (Erlang's grows).
pub fn bitwise_shift_left(x: i64, y: i64) -> i64 {
    if y < 0 {
        bitwise_shift_right(x, y.saturating_neg())
    } else if y >= 64 {
        0
    } else {
        x << y
    }
}

/// Erlang's `bsr`: an arithmetic shift, so a negative number stays negative.
pub fn bitwise_shift_right(x: i64, y: i64) -> i64 {
    if y < 0 {
        bitwise_shift_left(x, y.saturating_neg())
    } else {
        x >> y.min(63)
    }
}

#[cfg(test)]
mod patch_0075_tests {
    use super::*;

    #[test]
    fn bitwise_functions_match_erlang() {
        assert_eq!(bitwise_and(12, 10), 8);
        assert_eq!(bitwise_or(12, 10), 14);
        assert_eq!(bitwise_exclusive_or(12, 10), 6);
        assert_eq!(bitwise_not(0), -1);
        assert_eq!(bitwise_shift_left(1, 4), 16);
        assert_eq!(bitwise_shift_left(16, -2), 4);
        assert_eq!(bitwise_shift_right(-16, 2), -4);
        assert_eq!(bitwise_shift_right(-1, 100), -1);
        assert_eq!(bitwise_shift_right(5, 100), 0);
    }
}

#[cfg(test)]
mod clamp_tests {
    use super::*;

    #[test]
    fn clamp_with_bounds_the_other_way_round_stays_between_them() {
        assert_eq!(clamp(15, 0, 10), 10);
        assert_eq!(clamp(5, 10, 0), 5);
        assert_eq!(clamp(15, 10, 0), 10);
        assert_eq!(clamp(-3, 10, 0), 0);
    }
}

#[cfg(test)]
mod power_finite_tests {
    use super::*;

    #[test]
    #[should_panic(expected = "float overflow")]
    fn power_past_the_largest_float_stops() {
        let _ = power(2, 2000.0);
    }
}
