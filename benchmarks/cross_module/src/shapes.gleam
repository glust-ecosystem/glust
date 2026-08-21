// benchmarks/cross_module/src/shapes.gleam
pub type Point {
  Point(x: Int, y: Int)
}

pub type Color {
  Red
  Green
  Blue
}

pub fn origin() -> Point {
  Point(0, 0)
}

pub fn double(x: Int) -> Int {
  x * 2
}