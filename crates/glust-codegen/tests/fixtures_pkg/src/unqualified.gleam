//// Functions imported by name: called, piped into, renamed and passed as
//// values, and constants imported by name. Rust only sees `shapes::double`,
//// so each needs its path.
import shapes.{type Point, double, labels, origin as start, step as stride}

pub fn quadruple(x: Int) -> Int {
  x |> double |> double
}

pub fn first() -> Point {
  start()
}

pub fn doubler() -> fn(Int) -> Int {
  double
}

pub fn stepped(x: Int) -> Int {
  x + stride
}

pub fn first_label() -> List(String) {
  labels
}
