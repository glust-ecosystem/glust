import gleam/float
import gleam/int
import gleam/order.{type Order}

pub fn safe_ratio(a: Float, b: Float) -> Result(Float, Nil) {
  float.divide(a, by: b)
}

pub fn rounded(x: Float) -> Float {
  float.to_precision(x, 2)
}

pub fn growth(x: Float) -> Result(Float, Nil) {
  float.logarithm(float.exponential(x))
}

pub fn near(a: Float, b: Float) -> Order {
  float.loosely_compare(a, with: b, tolerating: 0.01)
}

pub fn flags(x: Int) -> Int {
  int.bitwise_and(x, 255)
  |> int.bitwise_or(1)
  |> int.bitwise_exclusive_or(2)
  |> int.bitwise_shift_left(3)
  |> int.bitwise_shift_right(1)
  |> int.bitwise_not
}
