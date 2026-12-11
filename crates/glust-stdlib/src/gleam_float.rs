//! Rust implementation of `gleam/float`.

pub fn add(a: f64, b: f64) -> f64 {
    a + b
}

pub fn subtract(a: f64, b: f64) -> f64 {
    a - b
}

pub fn multiply(a: f64, b: f64) -> f64 {
    a * b
}

pub fn divide(a: f64, b: f64) -> f64 {
    a / b
}

/// As in Gleam, a whole number keeps its `.0` (`1.0`, not `1`). Rust's
/// `Debug` format does that, and uses an exponent for very large or small
/// values (`1e21`).
pub fn to_string(x: f64) -> String {
    format!("{x:?}")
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
    x.round() as i64
}

pub fn truncate(x: f64) -> i64 {
    x.trunc() as i64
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
    fn floor_and_ceiling_are_floats_as_in_gleam() {
        assert_eq!(super::floor(2.5), 2.0);
        assert_eq!(super::floor(-1.5), -2.0);
        assert_eq!(super::ceiling(1.25), 2.0);
        assert_eq!(super::to_string(super::ceiling(-0.5)), "-0.0");
    }
}
