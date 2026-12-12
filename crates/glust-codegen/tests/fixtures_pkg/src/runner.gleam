import shapes as s

pub fn shift(p: s.Point, dx: Int) -> s.Point {
  case p {
    s.Point(x, y) -> s.Point(x + dx, y)
  }
}

pub fn run(x: Int) -> Int {
  x |> s.double |> s.double
}

pub fn initial() -> s.Point {
  s.origin()
}

pub fn color_name(color: s.Color) -> String {
  case color {
    s.Red -> "red"
    s.Green -> "green"
  }
}

pub fn describe(p: s.Point) -> String {
  case p.x {
    0 -> "on axis"
    _ -> "off axis"
  }
}
/// Constants read through the module name, in an expression and a guard,
/// next to locals that take the same names.
pub fn stepped(step: Int, unit_name: String) -> #(Int, String) {
  case step {
    n if n > s.step -> #(n + s.step, unit_name <> s.unit_name)
    _ -> #(s.step, s.unit_name)
  }
}
