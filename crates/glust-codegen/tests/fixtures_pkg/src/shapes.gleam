pub type Point {
  Point(x: Int, y: Int)
}

pub type Color {
  Red
  Green
}

pub fn double(x: Int) -> Int {
  x * 2
}

pub fn origin() -> Point {
  Point(0, 0)
}

pub fn move_point(point: Point, dx: Int) -> Point {
  Point(point.x + dx, point.y)
}

pub fn fav_color() -> Color {
  Red
}

pub const step = 2

pub const labels = ["a", "b"]

pub const unit_name = "metre"
