// benchmarks/cross_module/src/runner.gleam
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
    s.Blue -> "blue"
  }
}

pub fn describe(p: s.Point) -> String {
  case p.x {
    0 -> "on axis"
    _ -> "off axis"
  }
}

pub fn main() {
  let p = s.Point(5, 10)
  let shifted = shift(p, 3)
  io.println("shifted: (" <> int.to_string(shifted.x) <> ", " <> int.to_string(shifted.y) <> ")")
  
  io.println("run(5): " <> int.to_string(run(5)))
  
  let origin = initial()
  io.println("origin: (" <> int.to_string(origin.x) <> ", " <> int.to_string(origin.y) <> ")")
  
  io.println("color: " <> color_name(s.Red))
  
  io.println("describe: " <> describe(s.Point(0, 5)))
}