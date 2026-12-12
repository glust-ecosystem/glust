import point.{type Point, Point}

pub fn shift(p: Point) -> Point {
  Point(..p, x: p.x + 1)
}

pub fn run() -> Int {
  shift(point.origin()).x
}
