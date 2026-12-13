import gleam/order.{type Order}

pub fn add(a: Int, b: Int) -> Int {
  a + b
}

pub fn subtract(a: Int, b: Int) -> Int {
  a - b
}

pub fn multiply(a: Int, b: Int) -> Int {
  a * b
}

pub fn divide(a: Int, by b: Int) -> Result(Int, Nil) {
  case b {
    0 -> Error(Nil)
    _ -> Ok(a / b)
  }
}

pub fn remainder(a: Int, by b: Int) -> Result(Int, Nil) {
  case b {
    0 -> Error(Nil)
    _ -> Ok(a % b)
  }
}

pub fn to_string(x: Int) -> String {
  todo
}

pub fn min(a: Int, b: Int) -> Int {
  case a < b {
    True -> a
    False -> b
  }
}

pub fn max(a: Int, b: Int) -> Int {
  case a > b {
    True -> a
    False -> b
  }
}

pub fn parse(string: String) -> Result(Int, Nil) {
  todo
}

pub fn compare(a: Int, with b: Int) -> Order {
  todo
}

pub fn absolute_value(x: Int) -> Int {
  todo
}

pub fn clamp(x: Int, min min_bound: Int, max max_bound: Int) -> Int {
  todo
}

pub fn to_float(x: Int) -> Float {
  todo
}

// Added in patch 0033: the rest of Gleam's `gleam/int` that Glust can
// express, with Gleam's labels.

pub fn is_even(x: Int) -> Bool {
  todo
}

pub fn is_odd(x: Int) -> Bool {
  todo
}

pub fn negate(x: Int) -> Int {
  todo
}

pub fn sum(numbers: List(Int)) -> Int {
  todo
}

pub fn product(numbers: List(Int)) -> Int {
  todo
}

pub fn power(base: Int, of exponent: Float) -> Result(Float, Nil) {
  todo
}

pub fn square_root(x: Int) -> Result(Float, Nil) {
  todo
}

pub fn modulo(dividend: Int, by divisor: Int) -> Result(Int, Nil) {
  todo
}

pub fn floor_divide(dividend: Int, by divisor: Int) -> Result(Int, Nil) {
  todo
}

pub fn to_base_string(x: Int, base: Int) -> Result(String, Nil) {
  todo
}

pub fn to_base2(x: Int) -> String {
  todo
}

pub fn to_base8(x: Int) -> String {
  todo
}

pub fn to_base16(x: Int) -> String {
  todo
}

pub fn to_base36(x: Int) -> String {
  todo
}

pub fn base_parse(string: String, base: Int) -> Result(Int, Nil) {
  todo
}

pub fn digits(number: Int, base: Int) -> Result(List(Int), Nil) {
  todo
}

pub fn undigits(numbers: List(Int), base: Int) -> Result(Int, Nil) {
  todo
}

pub fn bitwise_and(x: Int, y: Int) -> Int {
  todo
}

pub fn bitwise_or(x: Int, y: Int) -> Int {
  todo
}

pub fn bitwise_exclusive_or(x: Int, y: Int) -> Int {
  todo
}

pub fn bitwise_not(x: Int) -> Int {
  todo
}

pub fn bitwise_shift_left(x: Int, y: Int) -> Int {
  todo
}

pub fn bitwise_shift_right(x: Int, y: Int) -> Int {
  todo
}

/// A random integer from 0 up to, not including, `max`.
pub fn random(max: Int) -> Int {
  todo
}
