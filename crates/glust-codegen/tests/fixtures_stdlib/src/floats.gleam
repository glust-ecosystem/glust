//// The `gleam/float` functions added in patch 0061.
import gleam/float
import gleam/order

pub fn stats(xs: List(Float)) -> #(Float, Float, Bool) {
  let total = float.sum(xs)
  let scaled = float.product([total, 2.0]) |> float.clamp(min: 0.0, max: 100.0)
  let root = case float.square_root(scaled) {
    Ok(r) -> r
    Error(_) -> 0.0
  }
  let p = float.power(2.0, of: 3.0)
  let m = float.modulo(5.0, by: 3.0)
  let close = float.loosely_equals(root, with: 1.0, tolerating: 0.5)
  let _ = #(p, m, float.parse("1.5"), float.negate(root))
  let _ = order.Lt == float.compare(float.min(1.0, 2.0), with: float.max(1.0, 2.0))
  #(total, root, close)
}
