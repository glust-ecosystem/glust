import gleam/order.{type Order}

pub fn add(a: Float, b: Float) -> Float {
  a +. b
}

pub fn subtract(a: Float, b: Float) -> Float {
  a -. b
}

pub fn multiply(a: Float, b: Float) -> Float {
  a *. b
}

/// As in Gleam's stdlib: an error when dividing by zero (the `/.`
/// operator gives `0.0` there instead).
pub fn divide(a: Float, by b: Float) -> Result(Float, Nil) {
  todo
}

pub fn to_string(x: Float) -> String {
  todo
}

/// As in Gleam's stdlib: the result is a `Float` (`floor(2.5)` is `2.0`).
/// Use `round` or `truncate` for an `Int`.
pub fn floor(x: Float) -> Float {
  todo
}

/// As in Gleam's stdlib: the result is a `Float` (`ceiling(2.5)` is `3.0`).
pub fn ceiling(x: Float) -> Float {
  todo
}

pub fn round(x: Float) -> Int {
  todo
}

pub fn truncate(x: Float) -> Int {
  todo
}

pub fn absolute_value(x: Float) -> Float {
  todo
}

pub fn parse(string: String) -> Result(Float, Nil) {
  todo
}

pub fn compare(a: Float, with b: Float) -> Order {
  todo
}

pub fn min(a: Float, b: Float) -> Float {
  todo
}

pub fn max(a: Float, b: Float) -> Float {
  todo
}

pub fn clamp(x: Float, min min_bound: Float, max max_bound: Float) -> Float {
  todo
}

pub fn negate(x: Float) -> Float {
  todo
}

pub fn sum(numbers: List(Float)) -> Float {
  todo
}

pub fn product(numbers: List(Float)) -> Float {
  todo
}

pub fn power(base: Float, of exponent: Float) -> Result(Float, Nil) {
  todo
}

pub fn square_root(x: Float) -> Result(Float, Nil) {
  todo
}

pub fn modulo(dividend: Float, by divisor: Float) -> Result(Float, Nil) {
  todo
}

pub fn loosely_equals(a: Float, with b: Float, tolerating tolerance: Float) -> Bool {
  todo
}

/// Rounds to `precision` decimal places; a negative precision rounds to
/// tens, hundreds and so on.
pub fn to_precision(x: Float, precision: Int) -> Float {
  todo
}

/// The natural logarithm; an error for zero or a negative number.
pub fn logarithm(x: Float) -> Result(Float, Nil) {
  todo
}

pub fn exponential(x: Float) -> Float {
  todo
}

/// `Eq` when the two are within the tolerance, otherwise as `compare`.
pub fn loosely_compare(
  a: Float,
  with b: Float,
  tolerating tolerance: Float,
) -> Order {
  todo
}

/// A random float, at least 0.0 and less than 1.0.
pub fn random() -> Float {
  todo
}
